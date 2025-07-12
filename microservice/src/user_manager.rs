pub struct UserManager {
    active_users: Vec<String>,
}

impl Default for UserManager {
    fn default() -> Self {
        Self::new()
    }
}

impl UserManager {
    pub fn new() -> Self {
        Self {
            active_users: Vec::new(),
        }
    }

    pub fn is_user_joined(&self, user: &String) -> bool {
        self.active_users.contains(user)
    }

    pub fn join_user(&mut self, user: String) {
        self.active_users.push(user);
    }
}
