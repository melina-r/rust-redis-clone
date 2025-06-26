#!/bin/bash

BIN=target/debug/client

{
  echo "127.0.0.1:6379"
  sleep 1
  echo "comandos"
  sleep 1
  echo "meet 127.0.0.1 16389"
  sleep 1
  echo "meet 127.0.0.1 16399"
} | $BIN