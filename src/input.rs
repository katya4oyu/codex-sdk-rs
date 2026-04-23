use std::path::PathBuf;

use codex_app_server_protocol::UserInput;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputItem {
    Text { text: String },
    Image { url: String },
    LocalImage { path: PathBuf },
    Skill { name: String, path: PathBuf },
    Mention { name: String, path: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Input {
    items: Vec<InputItem>,
}

impl Input {
    pub fn new(items: Vec<InputItem>) -> Self {
        Self { items }
    }

    pub fn items(&self) -> &[InputItem] {
        &self.items
    }

    pub(crate) fn into_wire(self) -> Vec<UserInput> {
        self.items
            .into_iter()
            .map(|item| match item {
                InputItem::Text { text } => UserInput::Text {
                    text,
                    text_elements: Vec::new(),
                },
                InputItem::Image { url } => UserInput::Image { url },
                InputItem::LocalImage { path } => UserInput::LocalImage { path },
                InputItem::Skill { name, path } => UserInput::Skill { name, path },
                InputItem::Mention { name, path } => UserInput::Mention { name, path },
            })
            .collect()
    }
}

impl From<&str> for Input {
    fn from(value: &str) -> Self {
        Self::new(vec![InputItem::Text {
            text: value.to_string(),
        }])
    }
}

impl From<String> for Input {
    fn from(value: String) -> Self {
        Self::new(vec![InputItem::Text { text: value }])
    }
}

impl From<Vec<InputItem>> for Input {
    fn from(value: Vec<InputItem>) -> Self {
        Self::new(value)
    }
}
