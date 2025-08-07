use std::process::{Command, Stdio, Child};
use std::{thread::sleep, time::Duration, io::Write};

fn spawn_node(config: &str, args: &[&str]) -> Child {
    let mut cmd_args = vec!["run", config];
    cmd_args.extend_from_slice(args);

    Command::new("cargo")
        .args(&cmd_args)
        .stdout(Stdio::null())  // O .inherit() si querés ver la salida
        .stderr(Stdio::null())
        .spawn()
        .expect(&format!("Error al iniciar nodo con config {config}"))
}

fn main() {
    let mut children = vec![];

    // Cluster A
    children.push(spawn_node("src/save_files/redisA.config", &[]));
    children.push(spawn_node("src/save_files/replA1.config", &["replicaof=127.0.0.1:17379"]));
    children.push(spawn_node("src/save_files/replA2.config", &["replicaof=127.0.0.1:17379"]));

    // Cluster B
    children.push(spawn_node("src/save_files/redisB.config", &[]));
    children.push(spawn_node("src/save_files/replB1.config", &["replicaof=127.0.0.1:17389"]));
    children.push(spawn_node("src/save_files/replB2.config", &["replicaof=127.0.0.1:17389"]));

    // Cluster C
    children.push(spawn_node("src/save_files/redisC.config", &[]));
    children.push(spawn_node("src/save_files/replC1.config", &["replicaof=127.0.0.1:17399"]));
    children.push(spawn_node("src/save_files/replC2.config", &["replicaof=127.0.0.1:17399"]));

    println!("Esperando que los nodos se estabilicen...");
    sleep(Duration::from_secs(5));

    println!("Enviando comandos MEET desde cliente...");

    // Ejecutar cliente y mandarle por stdin los comandos
    let mut client = Command::new("cargo")
        .args(["run", "--bin", "client"])
        .stdin(Stdio::piped())
        .spawn()
        .expect("Fallo al iniciar cliente");

    if let Some(stdin) = client.stdin.as_mut() {
        writeln!(stdin, "127.0.0.1:6379").unwrap();
        writeln!(stdin, "meet 127.0.0.1 16389").unwrap();
        writeln!(stdin, "meet 127.0.0.1 16399").unwrap();
    }

    println!("Cluster iniciado.");
}
