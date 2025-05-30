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
Para ejecutar un cliente por interfaz de consola se debe:
1 - Ejecutar desde la carpeta "server" el comando:
```
cargo run
```
2 - Ejecutar desde la carpeta "client" el comando:
```
cargo run
```
Por cada cliente que se quiera lanzar en simultáneo.


Para ejecutar un cliente con interfaz gráfica es el mismo procedimiento, con la diferencia de que el paso 2 debe realizarse en la carpeta "graphic-interface".


## Como testear
Se debe testear cada crate por separado. Para esto en cada se debe ubicar en cada una de las carpetas y relizar el comando:
```
cargo test
```