use crate::spreadsheet::SpreadSheet;
use crate::{document::Document, file::File, redis_router::RedisRouter};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

pub const DOCUMENTS_REDIS_KEY: &str = "documents";
pub const SPREADSHEETS_REDIS_KEY: &str = "spreadsheets";
pub const CONTROL_CHANNEL_NAME: &str = "control_channel";
pub const PROP_USERS_NAME: &str = "users";
pub const PROP_CONTENT_NAME: &str = "content";
pub const TYPE_JOIN: &str = "join";
pub const TYPE_UPDATE: &str = "update";
pub const TYPE_REPLACE_CONTENT: &str = "replace_content";
pub const TYPE_EXIT: &str = "exit";
pub const TYPE_ACCEPT_JOIN: &str = "accept_join";
pub const TYPE_CREATE: &str = "create";
pub const TYPE_DELETE: &str = "delete";
pub const TYPE_USER_REGISTER: &str = "register";
pub const TYPE_USER_LOGIN: &str = "login";
pub const LOG_PUBSUB_FILE: &str = "./microservice/src/logs/microservice_pubsub.log";
pub const TYPE_LIST_DOCUMENTS: &str = "list_documents";
pub const LOG_PERSISTENCE_FILE: &str = "./microservice/src/logs/microservice_persistence.log";
pub const ROUTER_LOG: &str = "./microservice/src/logs/microservice_router.log";
pub const CSV_EXTENSION: &str = "csv";
pub const DOC_EXTENSION: &str = "docx";

pub type DocumentsHashmap = HashMap<String, Document>;
pub type SpreadSheetsHashmap = HashMap<String, SpreadSheet>;
pub type FilesHashmap = HashMap<String, Box<dyn File>>;
pub type ArcMutexFilesHashmap = Arc<Mutex<FilesHashmap>>;
pub type ArcMutexDocumentsHashmap = Arc<Mutex<DocumentsHashmap>>;
pub type ArcMutexSpreadSheetsHashmap = Arc<Mutex<SpreadSheetsHashmap>>;
pub type ArcMutexRedisRouter = Arc<Mutex<RedisRouter>>;

pub fn get_key_for_document(name: &str, prop: &str) -> String {
    format!("{{{}}}{}", name, prop)
}
