struct EguiClientDocument{
    client: Client,
    message: String,
    server_response: Arc<Mutex<String>>,
}