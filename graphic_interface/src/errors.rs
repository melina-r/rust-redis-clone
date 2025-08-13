#[derive(Debug)]
pub enum GraphicInterfaceError {
    CantOpenRedisRouter,
}

impl GraphicInterfaceError {
    pub fn print(&self) {
        let message = match self {
            GraphicInterfaceError::CantOpenRedisRouter => "Can't connect with Redis Cluster",
        };
        println!("{}", message)
    }
}
