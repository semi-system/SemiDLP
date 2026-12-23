//! The subset of the Content Analysis SDK messages this spike needs.
//! Field numbers come from proto/content_analysis/sdk/analysis.proto in
//! https://github.com/chromium/content_analysis_sdk.

#[derive(Clone, PartialEq, prost::Message)]
pub struct ChromeToAgent {
    #[prost(message, optional, tag = "1")]
    pub request: Option<Request>,
    #[prost(message, optional, tag = "2")]
    pub ack: Option<Ack>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct Request {
    #[prost(string, optional, tag = "5")]
    pub request_token: Option<String>,
    #[prost(int32, optional, tag = "9")]
    pub connector: Option<i32>,
    #[prost(message, optional, tag = "10")]
    pub metadata: Option<Metadata>,
    #[prost(string, repeated, tag = "11")]
    pub tags: Vec<String>,
    #[prost(string, optional, tag = "13")]
    pub text: Option<String>,
    #[prost(string, optional, tag = "14")]
    pub file_path: Option<String>,
    #[prost(message, optional, tag = "18")]
    pub print: Option<PrintData>,
    #[prost(int32, optional, tag = "19")]
    pub reason: Option<i32>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct Metadata {
    #[prost(string, optional, tag = "1")]
    pub url: Option<String>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct PrintData {
    #[prost(int64, optional, tag = "2")]
    pub size: Option<i64>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct Ack {
    #[prost(int32, optional, tag = "2")]
    pub status: Option<i32>,
    #[prost(int32, optional, tag = "3")]
    pub final_action: Option<i32>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct AgentToChrome {
    #[prost(message, optional, tag = "1")]
    pub response: Option<Response>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct Response {
    #[prost(string, optional, tag = "1")]
    pub request_token: Option<String>,
    #[prost(message, repeated, tag = "4")]
    pub results: Vec<TagResult>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct TagResult {
    #[prost(string, optional, tag = "1")]
    pub tag: Option<String>,
    /// 1 = success, 2 = failure.
    #[prost(int32, optional, tag = "2")]
    pub status: Option<i32>,
    #[prost(message, repeated, tag = "3")]
    pub rules: Vec<Rule>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct Rule {
    /// 1 = report only, 2 = warn, 3 = block.
    #[prost(int32, optional, tag = "1")]
    pub action: Option<i32>,
    #[prost(string, optional, tag = "2")]
    pub name: Option<String>,
    #[prost(string, optional, tag = "3")]
    pub id: Option<String>,
}

pub fn connector_name(value: Option<i32>) -> &'static str {
    match value {
        Some(1) => "download",
        Some(2) => "file_attached",
        Some(3) => "bulk_text",
        Some(4) => "print",
        _ => "other",
    }
}

pub fn reason_name(value: Option<i32>) -> &'static str {
    match value {
        Some(1) => "paste",
        Some(2) => "drag_drop",
        Some(3) => "file_picker",
        Some(4) => "print_preview",
        Some(5) => "system_print",
        _ => "-",
    }
}
