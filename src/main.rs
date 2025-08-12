use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Write;
use time::{OffsetDateTime, format_description};

#[derive(Debug, Serialize, Deserialize)]
pub struct ChatExport {
    pub id: String,
    pub user_id: String,
    pub title: String,
    pub chat: Chat,
    pub updated_at: u64,
    pub created_at: u64,
    pub share_id: Option<String>,
    pub archived: bool,
    pub pinned: bool,
    pub meta: Meta,
    pub folder_id: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Chat {
    pub id: String,
    pub title: String,
    pub models: Vec<String>,
    pub params: HashMap<String, serde_json::Value>,
    pub history: History,
    pub messages: Vec<Message>,
    pub tags: Vec<serde_json::Value>,
    pub timestamp: u64,
    pub files: Vec<serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct History {
    pub messages: HashMap<String, HistoryMessage>,
    #[serde(rename = "currentId")]
    pub current_id: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct HistoryMessage {
    pub id: String,
    #[serde(rename = "parentId")]
    pub parent_id: Option<String>,
    #[serde(rename = "childrenIds")]
    pub children_ids: Vec<String>,
    pub role: String,
    pub content: String,
    pub timestamp: u64,
    pub models: Option<Vec<String>>,
    pub model: Option<String>,
    #[serde(rename = "modelName")]
    pub model_name: Option<String>,
    #[serde(rename = "modelIdx")]
    pub model_idx: Option<u32>,
    #[serde(rename = "lastSentence")]
    pub last_sentence: Option<String>,
    pub usage: Option<Usage>,
    pub done: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Message {
    pub id: String,
    #[serde(rename = "parentId")]
    pub parent_id: Option<String>,
    #[serde(rename = "childrenIds")]
    pub children_ids: Vec<String>,
    pub role: String,
    pub content: String,
    pub timestamp: u64,
    pub models: Option<Vec<String>>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Usage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Meta {
    pub tags: Vec<serde_json::Value>,
}

#[derive(Debug, Serialize)]
pub struct MarkdownMetadata {
    pub title: String,
    pub tags: Vec<String>,
    pub last_updated: String,
    pub created: String,
    pub alias: String,
}

fn build_chat_tree(history: &History) -> Vec<HistoryMessage> {
    let current_id = history.current_id.clone();
    let mut stack = Vec::with_capacity(history.messages.len());
    let mut current_message = history.messages.get(&current_id).unwrap().clone();
    loop {
        stack.push(current_message.clone());
        if let Some(parent_id) = current_message.parent_id.clone() {
            current_message = history.messages.get(&parent_id).unwrap().clone();
        } else {
            break;
        }
    }
    stack.reverse();
    stack
}

fn main() -> std::io::Result<()> {
    let args = std::env::args().skip(1);
    for arg in args {
        let filepath = std::path::Path::new(&arg);
        let file = std::fs::read_to_string(filepath)?;
        let mut chat_exports: Vec<ChatExport> = serde_json::from_str(&file)?;
        if chat_exports.is_empty() {
            eprintln!("No chat exports found");
            return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "No chat exports found"));
        }
        let chat = chat_exports.pop().unwrap();
        let last_updated: OffsetDateTime = OffsetDateTime::from_unix_timestamp(chat.updated_at as i64).unwrap();
        let created: OffsetDateTime  = OffsetDateTime::from_unix_timestamp(chat.created_at as i64).unwrap();
        let format_description = format_description::parse("[year]-[month]-[day]T[hour]:[minute]:[second]").unwrap();

        let tags = chat.meta.tags.iter()
            .map(|t| {
                if t.is_string() {
                    t.as_str().unwrap()
                } else {
                    t.as_object().unwrap().get("id").unwrap().as_str().unwrap()
                }
            })
            .map(|t| t.to_string())
            .collect::<Vec<String>>();

        let metadata = MarkdownMetadata {
            tags,
            // 2020-08-21T10:30:00
            last_updated: last_updated.format(&format_description).unwrap(),
            title: chat.title.clone(),
            created: created.format(&format_description).unwrap(),
            alias: chat.title.clone(),
        };

        let mut buf = filepath.to_path_buf();
        buf.set_extension("md");
        let output_file = std::fs::File::create(buf)?;
        let mut writer = std::io::BufWriter::new(output_file);
        writeln!(writer, "---")?;
        serde_yaml::to_writer(&mut writer, &metadata).expect("Failed to write metadata");
        writeln!(writer, "---")?;

        writeln!(writer, "# {}", chat.title)?;

        for message in build_chat_tree(&chat.chat.history) {
            if message.role == "user" {
                writeln!(writer, "_You_  \n{}", message.content)?;
            } else {
                writeln!(writer, "*Model*: _{}_  ", message.model_name.as_ref().unwrap_or(&"None".to_string()))?;
                writeln!(writer, "{}", message.content)?;
            }
            writeln!(writer, "\n")?;
        }
    }

    Ok(())
}
