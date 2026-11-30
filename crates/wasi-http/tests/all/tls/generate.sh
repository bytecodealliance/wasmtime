#!/bin/sh
# Regenerates the test-only private CA and the server certificate it signs.
# The server certificate is valid for `127.0.0.1` and `localhost`. The CA key
# is discarded, so these files cannot be used to sign anything else.
set -eu
cd "$(dirname "$0")"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

cat > "$tmp/ca.ext" <<'EXT'
basicConstraints = critical, CA:TRUE
keyUsage = critical, keyCertSign, cRLSign
subjectKeyIdentifier = hash
EXT
cat > "$tmp/server.ext" <<'EXT'
basicConstraints = critical, CA:FALSE
keyUsage = critical, digitalSignature
extendedKeyUsage = serverAuth
subjectAltName = IP:127.0.0.1, DNS:localhost
authorityKeyIdentifier = keyid
EXT

openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -pkeyopt ec_param_enc:named_curve -out "$tmp/ca.key"
openssl req -new -sha256 -key "$tmp/ca.key" -subj "/CN=wasmtime-wasi-http test CA" -out "$tmp/ca.csr"
openssl x509 -req -sha256 -in "$tmp/ca.csr" -signkey "$tmp/ca.key" -days 36500 \
    -extfile "$tmp/ca.ext" -out ca.pem

openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -pkeyopt ec_param_enc:named_curve -out server.key
openssl req -new -sha256 -key server.key -subj "/CN=localhost" -out "$tmp/server.csr"
openssl x509 -req -sha256 -in "$tmp/server.csr" -CA ca.pem -CAkey "$tmp/ca.key" -set_serial 1 \
    -days 36500 -extfile "$tmp/server.ext" -out server.pem
