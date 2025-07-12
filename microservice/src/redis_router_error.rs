use std::fmt::{self};
#[derive(Debug, PartialEq)]

pub enum RedisRouterError {
    Error(String),
    RedirectError(String),
    NodeConnectionError(String),
    CannotFindNewNode,
}

impl fmt::Display for RedisRouterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RedisRouterError::Error(msg) => write!(f, "Ocurrio un error inesperado: {}", msg),
            RedisRouterError::RedirectError(addr) => {
                write!(f, "Error al redirigir al nodo: {}", addr)
            }
            RedisRouterError::NodeConnectionError(addr) => {
                write!(f, "Error al intentar conectar al nodo: {}", addr)
            }
            RedisRouterError::CannotFindNewNode => {
                write!(f, "No se pudo encontrar un nuevo nodo principal")
            }
        }
    }
}
