use ia_microservice::ai_microservice::AIMicroservice;

fn main() {
    match AIMicroservice::new() {
        Ok(_) => (),
        Err(e) => {
            println!("No se pudo crear el microservicio de ia: {}", e);
        }
    }
}
