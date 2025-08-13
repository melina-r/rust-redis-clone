# Taller de Programacion - Rust in Peace
## Integrantes
- Agustin De Toffoli
- Alan Cueto
- Felipe Varela Olid
- Melina Retamozo

## Como usar 

A continuacion se detallan los pasos para compilar y ejecutar el programa. 
Primariamiante hay que levantar el cluster en Docker, luego los microservicios y por último se levantan las interfaces gráficas a utilizar.

### Correr el Cluster
Dentro de la carpeta del proyecto se debera ejecutar el comando
```
docker compose --profile "initial-nodes" up --build
```

### Correr los microservicios
Una vez levantado correctamente el cluster, se ejecuta el comando
```
docker compose --profile "docsapp" up --build
```

### Detener los contenedores
Para detener tanto el cluster o los microservicios se debera usar el siguiente comando acompañado del nombre del contenedor a detener.
El primer ejemplo es para detener todo el cluster mientras que el segundo es para detener los microservicios.
```
docker stop redis-a redis-b redis-c redis-a1 redis-a2 redis-b1 redis-b2 redis-c1 redis-c2
docker stop microservice ia_microservice
```
Si quisieramos detenerlos todos se debe usar el comando:
```
docker stop $(docker ps -q)
```

### Destruir los contenedores
Para destruir tanto el cluster o los microservicios se debera usar el siguiente comando acompañado del nombre del contenedor a detener.
El primer ejemplo es para destruir todo el cluster mientras que el segundo es para destruir los microservicios.
```
docker rm redis-a redis-b redis-c redis-a1 redis-a2 redis-b1 redis-b2 redis-c1 redis-c2
docker rm microservice ia_microservice
```
Si quisieramos destruirlos todos se debe usar el comando:
```
docker rm $(docker ps -a -q)
```

### Interfaz Gráfica (Aplicación de documentos)
Para su ejecución debemos abrir una terminal y posicionarnos dentro de la carpeta graphic_interface, ejecutando el comando por cada interfaz que se desee abrir:
```
cargo run
```

## Como testear
Se puede testear cada crate por separado posicionandose en la carpeta correspondiente o todos los crates desde la raiz ejecutando el comando:
```
cargo test
```
