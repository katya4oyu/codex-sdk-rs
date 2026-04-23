use crate::ThreadItem;
use crate::ThreadTokenUsage;

#[derive(Debug, Clone)]
pub struct RunResult {
    pub final_response: Option<String>,
    pub items: Vec<ThreadItem>,
    pub usage: Option<ThreadTokenUsage>,
}
