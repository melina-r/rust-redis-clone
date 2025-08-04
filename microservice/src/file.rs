use crate::{redis_router::RedisRouter, utils::FilesHashmap};

pub trait File: Send + Sync {
    fn update_content(&mut self, diff_op: &str);

    fn add_user(&mut self, username: &str);

    fn remove_user(&mut self, username: &str);

    fn get_users_joined(&self) -> String;

    fn is_user_joined(&self, username: &str) -> bool;

    //Guarda el nuevo archivo en redis y lo agrega al hashmap de archivos
    fn save_new_file(
        &self,
        router: &mut RedisRouter,
        files: &mut FilesHashmap,
        username: &str,
    ) -> Result<(), String>;

    //Actualiza el contenido del archivo en redis
    fn save_state(&self, router: &mut RedisRouter) -> Result<(), String>;

    fn get_serialized_content(&self) -> String;

    fn replace_content(&mut self, new_content: &str);
}
