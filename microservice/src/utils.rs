use std::{collections::HashMap, sync::{Arc, Mutex}};
use crate::{document::Document, redis_router::RedisRouter};

pub const DOCUMENTS_REDIS_KEY: &str = "documents";
pub const CONTROL_CHANNEL_NAME: &str = "control_channel";
pub const PROP_USERS_NAME: &str = "users";
pub const TYPE_JOIN: &str = "join";
pub const TYPE_UPDATE: &str = "update";
pub const TYPE_ACCEPT_JOIN: &str = "accept_join";
pub const TYPE_CREATE: &str = "create";
pub const TYPE_DELETE: &str = "delete";
pub const LOG_PUBSUB_FILE: &str = "src/logs/microservice_pubsub.log";
pub const LOG_PERSISTENCE_FILE: &str = "src/logs/microservice_persistence.log";

pub type DocumentsHashmap = HashMap<String, Document>;
pub type ArcMutexDocumentsHashmap = Arc<Mutex<DocumentsHashmap>>;
pub type ArcMutexRedisRouter = Arc<Mutex<RedisRouter>>;

pub fn get_key_for_document(name: &str, prop: &str) -> String {
    format!("{{{}}}{}", name, prop)
}