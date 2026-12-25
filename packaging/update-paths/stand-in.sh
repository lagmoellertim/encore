#!/usr/bin/env bash
# Makes this machine see a release that doesn't exist: github.com becomes a server of its own, whose latest.json announces
# the packages in a folder as a newer version. For throwaway CI machines only: it changes the hosts file and the trusted
# certificates. Download everything else first.
#
# Usage: stand-in.sh <folder with the packages and their .sig files> <the packages' version> <announced version>
set -euo pipefail
[[ ${GITHUB_ACTIONS:-} == true ]] || { echo "only for CI machines" >&2; exit 1; }
FILES=$1 VERSION=$2 ANNOUNCED=$3
HERE=$(cd "$(dirname "$0")" && pwd)
node scripts/make-latest-json.ts "$FILES" "$VERSION" lagmoellertim/encore
sed -i.bak -E -e "s#https://github.com/[^\"]*/#http://127.0.0.1:8123/#" -e "s/^  \"version\": \"[^\"]*\"/  \"version\": \"$ANNOUNCED\"/" "$FILES/latest.json"
head -c 200 "$FILES/latest.json"; echo

cd "$FILES"
cat > site.cnf << EOF
[req]
prompt = no
distinguished_name = name
[name]
CN = Encore update test
[ca]
basicConstraints = critical, CA:TRUE
keyUsage = critical, keyCertSign, cRLSign
subjectKeyIdentifier = hash
[site]
basicConstraints = critical, CA:FALSE
keyUsage = critical, digitalSignature
extendedKeyUsage = serverAuth
subjectAltName = DNS:github.com
subjectKeyIdentifier = hash
authorityKeyIdentifier = keyid
EOF
openssl ecparam -name prime256v1 -genkey -noout -out ca.key
openssl ecparam -name prime256v1 -genkey -noout -out site.key
openssl req -x509 -new -key ca.key -sha256 -days 30 -config site.cnf -extensions ca -out ca.crt
openssl req -new -key site.key -sha256 -config site.cnf -out site.csr
openssl x509 -req -in site.csr -CA ca.crt -CAkey ca.key -set_serial 2 -sha256 -days 30 -extfile site.cnf -extensions site -out site.crt

case $(uname) in
  Darwin)
    sudo security add-trusted-cert -d -r trustRoot -k /Library/Keychains/System.keychain ca.crt
    echo '127.0.0.1 github.com' | sudo tee -a /etc/hosts
    sudo dscacheutil -flushcache
    sudo nohup python3 "$HERE/release-page.py" "$PWD" > "$RUNNER_TEMP/release-page.log" 2>&1 &
    ;;
  Linux)
    sudo cp ca.crt /usr/local/share/ca-certificates/encore-update-test.crt
    sudo update-ca-certificates
    echo '127.0.0.1 github.com' | sudo tee -a /etc/hosts
    sudo nohup python3 "$HERE/release-page.py" "$PWD" > "$RUNNER_TEMP/release-page.log" 2>&1 &
    ;;
  *)
    certutil.exe -addstore Root ca.crt
    printf '\r\n127.0.0.1 github.com\r\n' >> /c/Windows/System32/drivers/etc/hosts
    ipconfig.exe //flushdns > /dev/null
    nohup python "$(cygpath -w "$HERE/release-page.py")" "$(cygpath -w "$PWD")" > "$(cygpath "$RUNNER_TEMP")/release-page.log" 2>&1 &
    ;;
esac
# The server takes a while on a slow machine
curl -sS --retry 30 --retry-delay 1 --retry-connrefused --cacert ca.crt --ssl-no-revoke https://github.com/lagmoellertim/encore/releases/latest/download/latest.json | head -c 100
