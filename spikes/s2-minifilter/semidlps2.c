/*
 * Spike S2: can a minifilter follow sensitive data from a file, through a
 * process, into a new file, and stop it at an exit volume?
 *
 * Throwaway code for a virtual machine with test signing enabled.
 *
 *  - A file is sensitive if its path contains \SemiDLP-Secret\ or if it carries
 *    the kernel-only extended attribute $KERNEL.SEMIDLP.
 *  - A process that reads a sensitive file is marked. Its children inherit the
 *    mark. Files it opens for writing get the attribute.
 *  - Every volume except the system volume counts as an exit. Marked processes
 *    cannot write there.
 *  - A process that already has a file open for writing on an exit cannot read
 *    a sensitive file (stops "open the USB file first, read the secret later").
 *  - explorer.exe is marked per thread, and only while that thread has a sensitive
 *    file open. A copy opens the source before the destination, so the copy is
 *    caught, and the next ordinary copy is not.
 */

#include <fltKernel.h>
#include <ntstrsafe.h>

#define TAG 'pLDS'
#define MAX_ENTRIES 1024
#define LOG(...) DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL, "SEMIDLP " __VA_ARGS__)

#define WRITE_ACCESS (FILE_WRITE_DATA | FILE_APPEND_DATA)

typedef struct _ENTRY {
    HANDLE Pid;      /* NULL means the slot is free */
    HANDLE Tid;      /* set only for per-thread marks */
    BOOLEAN Marked;
    LONG ExitHandles; /* files open for writing on an exit volume */
    LONG SecretHandles; /* per-thread marks only: sensitive files still open */
} ENTRY;

typedef struct _INSTANCE {
    BOOLEAN IsExit;
} INSTANCE;

typedef struct _HANDLE_CONTEXT {
    HANDLE Pid;
    HANDLE Tid; /* set for a sensitive file, NULL for a file on an exit volume */
} HANDLE_CONTEXT;

static PFLT_FILTER Filter;
static EX_PUSH_LOCK TableLock;
static ENTRY Table[MAX_ENTRIES];
static BOOLEAN ProcessCallbackSet;

static const UNICODE_STRING SecretFolder = RTL_CONSTANT_STRING(L"*\\SEMIDLP-SECRET\\*");
static const UNICODE_STRING ExplorerName = RTL_CONSTANT_STRING(L"*\\EXPLORER.EXE");
#define EA_NAME "$KERNEL.SEMIDLP"

DRIVER_INITIALIZE DriverEntry;

/* ---- marks ------------------------------------------------------------- */

/* Caller holds TableLock exclusively. */
static ENTRY *FindOrAdd(HANDLE Pid, HANDLE Tid, BOOLEAN Add)
{
    ENTRY *free = NULL;
    ULONG i;

    for (i = 0; i < MAX_ENTRIES; i++) {
        if (Table[i].Pid == Pid && Table[i].Tid == Tid) {
            return &Table[i];
        }
        if (free == NULL && Table[i].Pid == NULL) {
            free = &Table[i];
        }
    }
    if (Add && free != NULL) {
        RtlZeroMemory(free, sizeof(*free));
        free->Pid = Pid;
        free->Tid = Tid;
        return free;
    }
    return NULL;
}

/* Caller holds TableLock. */
static BOOLEAN IsMarkedLocked(HANDLE Pid, HANDLE Tid)
{
    ULONG i;

    for (i = 0; i < MAX_ENTRIES; i++) {
        if (Table[i].Pid == Pid && Table[i].Marked &&
            (Table[i].Tid == NULL || Table[i].Tid == Tid)) {
            return TRUE;
        }
    }
    return FALSE;
}

static BOOLEAN IsMarked(HANDLE Pid, HANDLE Tid)
{
    BOOLEAN marked;

    FltAcquirePushLockShared(&TableLock);
    marked = IsMarkedLocked(Pid, Tid);
    FltReleasePushLock(&TableLock);
    return marked;
}

/*
 * The next two functions check and update under one exclusive lock. Two threads
 * of a process therefore cannot get a secret and an exit at the same time.
 * Both fail when the table is full, and callers then refuse the open.
 */

/* Marks a process, or one thread if Tid is set. */
static BOOLEAN TryMark(HANDLE Pid, HANDLE Tid)
{
    ENTRY *process;
    ENTRY *entry = NULL;

    FltAcquirePushLockExclusive(&TableLock);
    process = FindOrAdd(Pid, NULL, FALSE);
    if (Tid != NULL || process == NULL || process->ExitHandles == 0) {
        entry = FindOrAdd(Pid, Tid, TRUE);
        if (entry != NULL) {
            entry->Marked = TRUE;
            if (Tid != NULL) {
                entry->SecretHandles++;
            }
        }
    }
    FltReleasePushLock(&TableLock);
    return entry != NULL;
}

/* Records a file opened for writing on an exit volume. */
static BOOLEAN TryAddExitHandle(HANDLE Pid, HANDLE Tid)
{
    ENTRY *entry = NULL;

    FltAcquirePushLockExclusive(&TableLock);
    if (!IsMarkedLocked(Pid, Tid)) {
        entry = FindOrAdd(Pid, NULL, TRUE);
        if (entry != NULL) {
            entry->ExitHandles++;
        }
    }
    FltReleasePushLock(&TableLock);
    return entry != NULL;
}

static VOID RemoveExitHandle(HANDLE Pid)
{
    ENTRY *entry;

    FltAcquirePushLockExclusive(&TableLock);
    entry = FindOrAdd(Pid, NULL, FALSE);
    if (entry != NULL && entry->ExitHandles > 0) {
        entry->ExitHandles--;
    }
    FltReleasePushLock(&TableLock);
}

/* Drops a per-thread mark when the last sensitive file is closed. */
static VOID RemoveSecretHandle(HANDLE Pid, HANDLE Tid)
{
    ENTRY *entry;

    FltAcquirePushLockExclusive(&TableLock);
    entry = FindOrAdd(Pid, Tid, FALSE);
    if (entry != NULL && --entry->SecretHandles <= 0) {
        RtlZeroMemory(entry, sizeof(*entry));
    }
    FltReleasePushLock(&TableLock);
}

static VOID ProcessNotify(PEPROCESS Process, HANDLE ProcessId, PPS_CREATE_NOTIFY_INFO Info)
{
    ULONG i;

    UNREFERENCED_PARAMETER(Process);
    if (Info != NULL) {
        /* Use the creator, not the parent: the parent can be spoofed. */
        if (IsMarked(Info->CreatingThreadId.UniqueProcess, Info->CreatingThreadId.UniqueThread) ||
            IsMarked(Info->ParentProcessId, NULL)) {
            if (TryMark(ProcessId, NULL)) {
                LOG("INHERIT pid=%p from=%p\n", ProcessId, Info->CreatingThreadId.UniqueProcess);
            } else {
                Info->CreationStatus = STATUS_ACCESS_DENIED;
            }
        }
        return;
    }
    FltAcquirePushLockExclusive(&TableLock);
    for (i = 0; i < MAX_ENTRIES; i++) {
        if (Table[i].Pid == ProcessId) {
            RtlZeroMemory(&Table[i], sizeof(Table[i]));
        }
    }
    FltReleasePushLock(&TableLock);
}

static BOOLEAN IsExplorer(VOID)
{
    PUNICODE_STRING image = NULL;
    BOOLEAN result = FALSE;

    if (NT_SUCCESS(SeLocateProcessImageName(PsGetCurrentProcess(), &image)) && image != NULL) {
        result = FsRtlIsNameInExpression((PUNICODE_STRING)&ExplorerName, image, TRUE, NULL);
        ExFreePool(image);
    }
    return result;
}

/* ---- labels ------------------------------------------------------------ */

static BOOLEAN HasLabel(PCFLT_RELATED_OBJECTS Objects)
{
    UCHAR getBuffer[sizeof(FILE_GET_EA_INFORMATION) + sizeof(EA_NAME)] = { 0 };
    UCHAR eaBuffer[sizeof(FILE_FULL_EA_INFORMATION) + sizeof(EA_NAME) + 8] = { 0 };
    PFILE_GET_EA_INFORMATION get = (PFILE_GET_EA_INFORMATION)getBuffer;
    PFILE_FULL_EA_INFORMATION ea = (PFILE_FULL_EA_INFORMATION)eaBuffer;
    ULONG returned = 0;

    get->EaNameLength = sizeof(EA_NAME) - 1;
    RtlCopyMemory(get->EaName, EA_NAME, sizeof(EA_NAME));
    return NT_SUCCESS(FltQueryEaFile(Objects->Instance, Objects->FileObject, eaBuffer,
                                     sizeof(eaBuffer), TRUE, get, sizeof(getBuffer), NULL,
                                     TRUE, &returned)) &&
           ea->EaValueLength != 0;
}

/*
 * FltSetEaFile is not enough: NTFS ignores $KERNEL attributes unless the request
 * is flagged as a kernel call, and still reports success. So use the routine that
 * sets the flag, and read the label back.
 */
static BOOLEAN EnsureLabel(PCFLT_RELATED_OBJECTS Objects)
{
    UCHAR buffer[sizeof(FILE_FULL_EA_INFORMATION) + sizeof(EA_NAME) + 8] = { 0 };
    PFILE_FULL_EA_INFORMATION ea = (PFILE_FULL_EA_INFORMATION)buffer;
    NTSTATUS status;
    BOOLEAN labelled;

    if (HasLabel(Objects)) {
        return TRUE;
    }
    ea->EaNameLength = sizeof(EA_NAME) - 1;
    ea->EaValueLength = 1;
    RtlCopyMemory(ea->EaName, EA_NAME, sizeof(EA_NAME));
    ea->EaName[sizeof(EA_NAME)] = 1;
    status = FsRtlSetKernelEaFile(Objects->FileObject, buffer, sizeof(buffer));
    labelled = HasLabel(Objects);
    LOG("LABEL ok=%d status=%08x pid=%p file=%wZ\n", labelled, status, PsGetCurrentProcessId(),
        &Objects->FileObject->FileName);
    return labelled;
}

static BOOLEAN IsInSecretFolder(PFLT_CALLBACK_DATA Data)
{
    PFLT_FILE_NAME_INFORMATION name;
    BOOLEAN result = FALSE;

    if (NT_SUCCESS(FltGetFileNameInformation(
            Data, FLT_FILE_NAME_NORMALIZED | FLT_FILE_NAME_QUERY_DEFAULT, &name))) {
        result = FsRtlIsNameInExpression((PUNICODE_STRING)&SecretFolder, &name->Name, TRUE, NULL);
        FltReleaseFileNameInformation(name);
    }
    return result;
}

/* ---- file system callbacks --------------------------------------------- */

static BOOLEAN IsExit(PCFLT_RELATED_OBJECTS Objects)
{
    INSTANCE *context;
    BOOLEAN isExit = FALSE;

    if (NT_SUCCESS(FltGetInstanceContext(Objects->Instance, (PFLT_CONTEXT *)&context))) {
        isExit = context->IsExit;
        FltReleaseContext(context);
    }
    return isExit;
}

static FLT_PREOP_CALLBACK_STATUS Deny(PFLT_CALLBACK_DATA Data)
{
    Data->IoStatus.Status = STATUS_ACCESS_DENIED;
    Data->IoStatus.Information = 0;
    return FLT_PREOP_COMPLETE;
}

static FLT_PREOP_CALLBACK_STATUS FLTAPI PreCreate(PFLT_CALLBACK_DATA Data,
                                                 PCFLT_RELATED_OBJECTS Objects,
                                                 PVOID *Context)
{
    ACCESS_MASK access = Data->Iopb->Parameters.Create.SecurityContext->DesiredAccess;
    ULONG disposition = Data->Iopb->Parameters.Create.Options >> 24;
    BOOLEAN writes;

    *Context = NULL;
    if (Data->RequestorMode == KernelMode ||
        FlagOn(Data->Iopb->OperationFlags, SL_OPEN_PAGING_FILE)) {
        return FLT_PREOP_SUCCESS_NO_CALLBACK;
    }
    writes = (access & (WRITE_ACCESS | GENERIC_WRITE | GENERIC_ALL | MAXIMUM_ALLOWED)) != 0 ||
             (disposition != FILE_OPEN);
    if (writes && IsExit(Objects) &&
        IsMarked(PsGetCurrentProcessId(), PsGetCurrentThreadId())) {
        LOG("BLOCK exit write pid=%p file=%wZ\n", PsGetCurrentProcessId(),
            &Data->Iopb->TargetFileObject->FileName);
        return Deny(Data);
    }
    return FLT_PREOP_SUCCESS_WITH_CALLBACK;
}

static VOID RefuseOpen(PFLT_CALLBACK_DATA Data, PCFLT_RELATED_OBJECTS Objects)
{
    FltCancelFileOpen(Objects->Instance, Objects->FileObject);
    Data->IoStatus.Status = STATUS_ACCESS_DENIED;
    Data->IoStatus.Information = 0;
}

/* Lets PreCleanup undo what the open recorded. */
static NTSTATUS RememberHandle(PCFLT_RELATED_OBJECTS Objects, HANDLE Pid, HANDLE Tid)
{
    HANDLE_CONTEXT *context;
    NTSTATUS status = FltAllocateContext(Filter, FLT_STREAMHANDLE_CONTEXT, sizeof(HANDLE_CONTEXT),
                                         NonPagedPoolNx, (PFLT_CONTEXT *)&context);

    if (NT_SUCCESS(status)) {
        context->Pid = Pid;
        context->Tid = Tid;
        status = FltSetStreamHandleContext(Objects->Instance, Objects->FileObject,
                                           FLT_SET_CONTEXT_KEEP_IF_EXISTS, context, NULL);
        FltReleaseContext(context);
    }
    return status;
}

static FLT_POSTOP_CALLBACK_STATUS FLTAPI PostCreate(PFLT_CALLBACK_DATA Data,
                                                   PCFLT_RELATED_OBJECTS Objects,
                                                   PVOID Context, FLT_POST_OPERATION_FLAGS Flags)
{
    HANDLE pid = PsGetCurrentProcessId();
    HANDLE tid = PsGetCurrentThreadId();
    BOOLEAN isDirectory = FALSE;
    BOOLEAN explorer;

    UNREFERENCED_PARAMETER(Context);
    if (FlagOn(Flags, FLTFL_POST_OPERATION_DRAINING) || !NT_SUCCESS(Data->IoStatus.Status) ||
        Data->IoStatus.Status == STATUS_REPARSE) {
        return FLT_POSTOP_FINISHED_PROCESSING;
    }
    FltIsDirectory(Objects->FileObject, Objects->Instance, &isDirectory);
    if (isDirectory) {
        return FLT_POSTOP_FINISHED_PROCESSING;
    }

    if (IsExit(Objects)) {
        if (Objects->FileObject->WriteAccess) {
            /* Remember the handle, so that reading a secret later is refused. */
            if (!TryAddExitHandle(pid, tid)) {
                RefuseOpen(Data, Objects);
                return FLT_POSTOP_FINISHED_PROCESSING;
            }
            if (!NT_SUCCESS(RememberHandle(Objects, pid, NULL))) {
                RemoveExitHandle(pid);
                RefuseOpen(Data, Objects);
            }
        }
        return FLT_POSTOP_FINISHED_PROCESSING;
    }

    explorer = IsExplorer();
    if (Objects->FileObject->ReadAccess && (explorer || !IsMarked(pid, tid)) &&
        (IsInSecretFolder(Data) || HasLabel(Objects))) {
        if (!TryMark(pid, explorer ? tid : NULL)) {
            LOG("BLOCK secret read, exit already open pid=%p file=%wZ\n", pid,
                &Objects->FileObject->FileName);
            RefuseOpen(Data, Objects);
            return FLT_POSTOP_FINISHED_PROCESSING;
        }
        if (explorer && !NT_SUCCESS(RememberHandle(Objects, pid, tid))) {
            RemoveSecretHandle(pid, tid);
            RefuseOpen(Data, Objects);
            return FLT_POSTOP_FINISHED_PROCESSING;
        }
        LOG("MARK pid=%p tid=%p file=%wZ\n", pid, explorer ? tid : NULL,
            &Objects->FileObject->FileName);
    }

    if (Objects->FileObject->WriteAccess && IsMarked(pid, tid) && !EnsureLabel(Objects)) {
        RefuseOpen(Data, Objects);
    }
    return FLT_POSTOP_FINISHED_PROCESSING;
}

/* Labels files that the process opened before it read a secret, as tar does. */
static FLT_PREOP_CALLBACK_STATUS FLTAPI PreWrite(PFLT_CALLBACK_DATA Data,
                                                PCFLT_RELATED_OBJECTS Objects,
                                                PVOID *Context)
{
    *Context = NULL;
    if (Data->RequestorMode == KernelMode || FlagOn(Data->Iopb->IrpFlags, IRP_PAGING_IO) ||
        IsExit(Objects) || !IsMarked(PsGetCurrentProcessId(), PsGetCurrentThreadId())) {
        return FLT_PREOP_SUCCESS_NO_CALLBACK;
    }
    if (FLT_IS_FASTIO_OPERATION(Data)) {
        return FLT_PREOP_DISALLOW_FASTIO;
    }
    return EnsureLabel(Objects) ? FLT_PREOP_SUCCESS_NO_CALLBACK : Deny(Data);
}

static FLT_PREOP_CALLBACK_STATUS FLTAPI PreCleanup(PFLT_CALLBACK_DATA Data,
                                                  PCFLT_RELATED_OBJECTS Objects,
                                                  PVOID *Context)
{
    HANDLE_CONTEXT *handleContext;

    UNREFERENCED_PARAMETER(Data);
    *Context = NULL;
    if (NT_SUCCESS(FltGetStreamHandleContext(Objects->Instance, Objects->FileObject,
                                             (PFLT_CONTEXT *)&handleContext))) {
        if (handleContext->Tid != NULL) {
            RemoveSecretHandle(handleContext->Pid, handleContext->Tid);
        } else {
            RemoveExitHandle(handleContext->Pid);
        }
        FltReleaseContext(handleContext);
        FltDeleteStreamHandleContext(Objects->Instance, Objects->FileObject, NULL);
    }
    return FLT_PREOP_SUCCESS_NO_CALLBACK;
}

/* ---- setup -------------------------------------------------------------- */

static NTSTATUS FLTAPI InstanceSetup(PCFLT_RELATED_OBJECTS Objects,
                                     FLT_INSTANCE_SETUP_FLAGS Flags, DEVICE_TYPE DeviceType,
                                     FLT_FILESYSTEM_TYPE FileSystem)
{
    UNICODE_STRING systemRoot = RTL_CONSTANT_STRING(L"\\SystemRoot");
    OBJECT_ATTRIBUTES attributes;
    IO_STATUS_BLOCK io;
    HANDLE handle;
    PFILE_OBJECT file = NULL;
    PFLT_VOLUME systemVolume = NULL;
    INSTANCE *context;
    NTSTATUS status;

    UNREFERENCED_PARAMETER(Flags);
    UNREFERENCED_PARAMETER(FileSystem);
    if (DeviceType == FILE_DEVICE_CD_ROM_FILE_SYSTEM) {
        return STATUS_FLT_DO_NOT_ATTACH;
    }
    status = FltAllocateContext(Filter, FLT_INSTANCE_CONTEXT, sizeof(INSTANCE), NonPagedPoolNx,
                                (PFLT_CONTEXT *)&context);
    if (!NT_SUCCESS(status)) {
        return STATUS_FLT_DO_NOT_ATTACH;
    }
    context->IsExit = TRUE;
    InitializeObjectAttributes(&attributes, &systemRoot, OBJ_CASE_INSENSITIVE | OBJ_KERNEL_HANDLE,
                               NULL, NULL);
    status = ZwCreateFile(&handle, FILE_READ_ATTRIBUTES | SYNCHRONIZE, &attributes, &io, NULL,
                          FILE_ATTRIBUTE_NORMAL, FILE_SHARE_VALID_FLAGS, FILE_OPEN,
                          FILE_DIRECTORY_FILE | FILE_SYNCHRONOUS_IO_NONALERT, NULL, 0);
    if (NT_SUCCESS(status)) {
        status = ObReferenceObjectByHandle(handle, 0, *IoFileObjectType, KernelMode,
                                           (PVOID *)&file, NULL);
        if (NT_SUCCESS(status)) {
            if (NT_SUCCESS(FltGetVolumeFromFileObject(Filter, file, &systemVolume))) {
                context->IsExit = systemVolume != Objects->Volume;
                FltObjectDereference(systemVolume);
            }
            ObDereferenceObject(file);
        }
        ZwClose(handle);
    }
    status = FltSetInstanceContext(Objects->Instance, FLT_SET_CONTEXT_KEEP_IF_EXISTS, context,
                                   NULL);
    LOG("ATTACH exit=%d status=%08x\n", context->IsExit, status);
    FltReleaseContext(context);
    return NT_SUCCESS(status) ? STATUS_SUCCESS : STATUS_FLT_DO_NOT_ATTACH;
}

static VOID Cleanup(VOID)
{
    if (ProcessCallbackSet) {
        PsSetCreateProcessNotifyRoutineEx(ProcessNotify, TRUE);
        ProcessCallbackSet = FALSE;
    }
    if (Filter != NULL) {
        FltUnregisterFilter(Filter);
        Filter = NULL;
    }
    FltDeletePushLock(&TableLock);
}

static NTSTATUS FLTAPI Unload(FLT_FILTER_UNLOAD_FLAGS Flags)
{
    UNREFERENCED_PARAMETER(Flags);
    Cleanup();
    LOG("UNLOADED\n");
    return STATUS_SUCCESS;
}

static const FLT_CONTEXT_REGISTRATION Contexts[] = {
    { FLT_INSTANCE_CONTEXT, 0, NULL, sizeof(INSTANCE), TAG, NULL, NULL, NULL },
    { FLT_STREAMHANDLE_CONTEXT, 0, NULL, sizeof(HANDLE_CONTEXT), TAG, NULL, NULL, NULL },
    { FLT_CONTEXT_END }
};

static const FLT_OPERATION_REGISTRATION Operations[] = {
    { IRP_MJ_CREATE, 0, PreCreate, PostCreate, NULL },
    { IRP_MJ_WRITE, 0, PreWrite, NULL, NULL },
    { IRP_MJ_CLEANUP, 0, PreCleanup, NULL, NULL },
    { IRP_MJ_OPERATION_END }
};

static const FLT_REGISTRATION Registration = {
    sizeof(FLT_REGISTRATION), FLT_REGISTRATION_VERSION, 0, Contexts, Operations, Unload,
    InstanceSetup, NULL, NULL, NULL, NULL, NULL, NULL, NULL
};

NTSTATUS DriverEntry(PDRIVER_OBJECT DriverObject, PUNICODE_STRING RegistryPath)
{
    NTSTATUS status;

    UNREFERENCED_PARAMETER(RegistryPath);
    FltInitializePushLock(&TableLock);
    status = FltRegisterFilter(DriverObject, &Registration, &Filter);
    if (NT_SUCCESS(status)) {
        status = PsSetCreateProcessNotifyRoutineEx(ProcessNotify, FALSE);
        ProcessCallbackSet = NT_SUCCESS(status);
    }
    if (NT_SUCCESS(status)) {
        status = FltStartFiltering(Filter);
    }
    if (!NT_SUCCESS(status)) {
        Cleanup();
    }
    LOG("LOAD status=%08x\n", status);
    return status;
}
