//! Chat history: one JSON file per chat in the data folder, written atomically. Stays on this
//! computer; nothing is sent anywhere.

use crate::{store, store::err};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

/// A chat larger than this is not saved whole: very long chats are trimmed from the start.
const MAX_MESSAGES: usize = 500;
/// How much picture data (data: URL characters) one saved chat keeps. Older pictures are removed
/// from the file; the messages and their text stay.
const MAX_PICTURE_CHARS: usize = 64 * 1024 * 1024;
/// A partial answer is a few kilobytes; this only guards against a broken frontend.
const MAX_DRAFT_CHARS: usize = 1024 * 1024;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct StoredMsg {
    pub role: String,
    pub content: String,
    /// data: URLs of attached pictures
    pub images: Vec<String>,
    /// names of attached files and folders (their text is part of `content`)
    pub attachments: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Chat {
    pub id: String,
    pub title: String,
    /// unix ms
    pub created: i64,
    pub updated: i64,
    pub model: Option<String>,
    pub skill: Option<String>,
    pub messages: Vec<StoredMsg>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ChatMeta {
    pub id: String,
    pub title: String,
    pub updated: i64,
}

/// The answer as it was when the app last looked: merged into the chat on load if the app stopped
/// before the final save.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default, rename_all = "camelCase")]
struct Draft {
    /// unix ms
    updated: i64,
    content: String,
}

fn chats_dir() -> Result<PathBuf, String> {
    let d = store::data_dir()?.join("chats");
    fs::create_dir_all(&d).map_err(err)?;
    Ok(d)
}

fn drafts_dir() -> Result<PathBuf, String> {
    let d = store::data_dir()?.join("drafts");
    fs::create_dir_all(&d).map_err(err)?;
    Ok(d)
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn file_name(id: &str) -> Result<String, String> {
    if !store::valid_id(id) {
        return Err("неверный идентификатор чата".into());
    }
    Ok(format!("{id}.json"))
}

/// Chats newest first, by their last change.
pub fn sort_meta(mut list: Vec<ChatMeta>) -> Vec<ChatMeta> {
    list.sort_by_key(|c| std::cmp::Reverse(c.updated));
    list
}

#[tauri::command]
pub async fn chats_list() -> Result<Vec<ChatMeta>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let dir = chats_dir()?;
        let mut out = Vec::new();
        for e in fs::read_dir(&dir).map_err(err)?.flatten() {
            let p = e.path();
            if p.extension().is_none_or(|x| x != "json") {
                continue;
            }
            // a broken file must not hide the other chats
            if let Ok(c) = serde_json::from_str::<Chat>(&fs::read_to_string(&p).unwrap_or_default()) {
                if store::valid_id(&c.id) {
                    out.push(ChatMeta { id: c.id, title: c.title, updated: c.updated });
                }
            }
        }
        Ok(sort_meta(out))
    })
    .await
    .map_err(err)?
}

/// Drops the oldest pictures beyond the budget. Messages stay: only their picture data is removed.
fn trim_pictures(messages: &mut [StoredMsg], budget: usize) {
    let mut left = budget;
    for m in messages.iter_mut().rev() {
        let mut kept = Vec::new();
        for url in m.images.drain(..).rev() {
            if url.len() <= left {
                left -= url.len();
                kept.push(url);
            }
        }
        kept.reverse();
        m.images = kept;
    }
}

/// Removes a partial answer and its previous copy: after a full save neither must be restored.
fn remove_draft(name: &str) -> Result<(), String> {
    let dir = drafts_dir()?;
    for n in [name.to_string(), format!("{name}.bak")] {
        let p = dir.join(n);
        if p.exists() {
            fs::remove_file(p).map_err(err)?;
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn chat_load(id: String) -> Result<Chat, String> {
    let name = file_name(&id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut chat: Chat = store::load_json_in(&chats_dir()?, &name)?;
        let draft: Draft = store::load_json_in(&drafts_dir()?, &name)?;
        if !draft.content.trim().is_empty() {
            if let Some(last) = chat.messages.last_mut() {
                if last.role == "assistant" && last.content.is_empty() {
                    last.content = draft.content;
                    chat.updated = chat.updated.max(draft.updated);
                }
            }
        }
        // an empty placeholder whose answer never arrived must not look like a model still thinking
        if chat.messages.last().is_some_and(|m| m.role == "assistant" && m.content.trim().is_empty()) {
            chat.messages.pop();
        }
        Ok(chat)
    })
    .await
    .map_err(err)?
}

/// Saves the answer text while it streams. The full chat is written only at the end.
#[tauri::command]
pub async fn chat_draft(id: String, content: String) -> Result<(), String> {
    let name = file_name(&id)?;
    if content.len() > MAX_DRAFT_CHARS {
        return Err("ответ слишком длинный для автосохранения".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let draft = Draft { updated: now_ms(), content };
        store::write_json_in(&drafts_dir()?, &name, &serde_json::to_string(&draft).map_err(err)?)
    })
    .await
    .map_err(err)?
}

#[tauri::command]
pub async fn chat_save(mut chat: Chat) -> Result<(), String> {
    let name = file_name(&chat.id)?;
    if chat.messages.len() > MAX_MESSAGES {
        let cut = chat.messages.len() - MAX_MESSAGES;
        chat.messages.drain(..cut);
    }
    trim_pictures(&mut chat.messages, MAX_PICTURE_CHARS);
    tauri::async_runtime::spawn_blocking(move || {
        store::write_json_in(&chats_dir()?, &name, &serde_json::to_string(&chat).map_err(err)?)?;
        // the full state is on disk now: a partial answer would only be a stale copy
        let _ = remove_draft(&name);
        Ok(())
    })
    .await
    .map_err(err)?
}

#[tauri::command]
pub async fn chat_delete(id: String) -> Result<(), String> {
    let name = file_name(&id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let chats = chats_dir()?;
        let drafts = drafts_dir()?;
        for n in [name.clone(), format!("{name}.bak")] {
            for p in [chats.join(&n), drafts.join(&n)] {
                if p.exists() {
                    fs::remove_file(p).map_err(err)?;
                }
            }
        }
        Ok(())
    })
    .await
    .map_err(err)?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_chat_comes_first() {
        let l = sort_meta(vec![
            ChatMeta { id: "a".into(), title: "old".into(), updated: 1 },
            ChatMeta { id: "b".into(), title: "new".into(), updated: 3 },
            ChatMeta { id: "c".into(), title: "mid".into(), updated: 2 },
        ]);
        assert_eq!(l.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["b", "c", "a"]);
    }

    #[test]
    fn ids_that_could_escape_the_folder_are_refused() {
        assert!(file_name("../secret").is_err());
        assert!(file_name("a/b").is_err());
        assert_eq!(file_name("3f2b-9c1e").unwrap(), "3f2b-9c1e.json");
    }

    #[test]
    fn a_chat_round_trips_and_disappears_on_delete() {
        let id = "test-round-trip".to_string();
        let chat = Chat {
            id: id.clone(),
            title: "Тест".into(),
            created: 1,
            updated: 2,
            messages: vec![StoredMsg { role: "user".into(), content: "привет".into(), ..Default::default() }],
            ..Default::default()
        };
        tauri::async_runtime::block_on(chat_save(chat)).unwrap();
        let back = tauri::async_runtime::block_on(chat_load(id.clone())).unwrap();
        assert_eq!(back.messages[0].content, "привет");
        assert!(tauri::async_runtime::block_on(chats_list()).unwrap().iter().any(|c| c.id == id));
        tauri::async_runtime::block_on(chat_delete(id.clone())).unwrap();
        assert!(!tauri::async_runtime::block_on(chats_list()).unwrap().iter().any(|c| c.id == id));
    }

    #[test]
    fn newest_pictures_are_kept_and_old_ones_are_dropped_from_the_file() {
        let mut messages = vec![
            StoredMsg { role: "user".into(), content: "старое".into(), images: vec!["aaaaaaaa".into()], ..Default::default() },
            StoredMsg { role: "assistant".into(), content: "ответ".into(), ..Default::default() },
            StoredMsg { role: "user".into(), content: "новое".into(), images: vec!["bbbbbbbb".into(), "cccccccc".into()], ..Default::default() },
        ];
        trim_pictures(&mut messages, 16);
        assert_eq!(messages[0].content, "старое");
        assert!(messages[0].images.is_empty());
        assert_eq!(messages[2].images, ["bbbbbbbb", "cccccccc"]);
    }

    #[test]
    fn a_partial_answer_is_recovered_and_cleared_by_the_next_save() {
        let id = "test-draft-recovery".to_string();
        let save = |chat| tauri::async_runtime::block_on(chat_save(chat)).unwrap();
        let load = || tauri::async_runtime::block_on(chat_load(id.clone())).unwrap();

        save(Chat {
            id: id.clone(),
            title: "Тест".into(),
            messages: vec![
                StoredMsg { role: "user".into(), content: "вопрос".into(), ..Default::default() },
                StoredMsg { role: "assistant".into(), content: String::new(), ..Default::default() },
            ],
            ..Default::default()
        });
        tauri::async_runtime::block_on(chat_draft(id.clone(), "частичный".into())).unwrap();
        tauri::async_runtime::block_on(chat_draft(id.clone(), "частичный ответ".into())).unwrap();
        let recovered = load();
        assert_eq!(recovered.messages.last().unwrap().content, "частичный ответ");

        let mut full = recovered;
        full.messages.last_mut().unwrap().content = "полный ответ".into();
        save(full);
        assert_eq!(load().messages.last().unwrap().content, "полный ответ");
        for n in ["test-draft-recovery.json", "test-draft-recovery.json.bak"] {
            assert!(!drafts_dir().unwrap().join(n).exists(), "{n}");
        }

        // an empty answer that never arrived is removed instead of showing a spinner forever
        save(Chat {
            id: id.clone(),
            messages: vec![
                StoredMsg { role: "user".into(), content: "вопрос".into(), ..Default::default() },
                StoredMsg { role: "assistant".into(), content: String::new(), ..Default::default() },
            ],
            ..Default::default()
        });
        assert_eq!(load().messages.len(), 1);
        tauri::async_runtime::block_on(chat_delete(id.clone())).unwrap();
    }
}
