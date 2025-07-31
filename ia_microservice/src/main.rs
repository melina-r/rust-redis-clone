use ia_microservice::gemini_api::request_gemini;

fn main() {
    let response = request_gemini("devuelveme varios candidates");
    match response {
        Ok(text) => println!("Response: {}", text),
        Err(e) => eprintln!("Error: {}", e),
    }
}