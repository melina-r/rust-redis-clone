use microservice::microservice::Microservice;

fn main() {
    match Microservice::new() {
        Ok(_) => (),
        Err(e) => {
            println!("No se pudo crear el microservicio: {}", e);
            return;
        }
    };

    // loop {
    //     //TODO: sacar este loop, me sirvio por ahora pero no me gusta jaja, es por un error que me tiraba al leer del socket
    //     std::thread::sleep(std::time::Duration::from_secs(1));
    // }
}
