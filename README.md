# Taller de Programacion - Rust in Peace
## Integrantes
- Agustin De Toffoli
- Alan Cueto
- Felipe Varela Olid
- Melina Retamozo

## Como usar 

A continuacion se detallan los pasos para compilar y ejecutar el programa. 
Tenemos los siguientes crates implementados: `client`, `server`, `channels`, `graphic_interface`, `hashdata`, `protocol`, `writer`

### Compilacion
Se debe compilar cada crate por separado. Para esto en cada se debe ubicar en cada una de las carpetas y relizar el comando:
```
cargo build
```

### Como correr
Para iniciar el servidor por interfaz de consola se debe:

1 - Ejecutar un nodo master, desde la carpeta "server" el comando:
```
cargo run [DIRRECCION_DEL_CONFIG]
```
2 - Ejecutar un nodo replica desde la carpeta "server" el comando:
```
cargo run [DIRRECCION_DEL_CONFIG] replicaof=[IP_MASTER]:[PUERTO_REPLICAS_MASTER]
```
3 - Ejecutar desde la carpeta "client" el comando:
```
cargo run
```
```
[IP_NODO]:[PUERTO_CLIENTES_NODO]
```
Por cada cliente que se quiera lanzar en simultáneo.

4 - Para ejecutar un cliente con interfaz gráfica es el mismo procedimiento,desde n la carpeta "graphic-interface" el comando:
```
cargo run
```

## Como testear
Se debe testear cada crate por separado. Para esto en cada se debe ubicar en cada una de las carpetas y relizar el comando:
```
cargo test
```
