#!/usr/bin/env bash
# Signs files for kibaek's updater (crates/app/src/update_sig.rs): <file>.minisig next to each.
# The signature names the file and the version, and both are checked before an update goes in.
# MINISIGN_SECRET_KEY: the unencrypted secret key. Usage: sign-update.sh <version> <file>...
set -euo pipefail
version=$1
shift
command -v minisign > /dev/null || { sudo apt-get update -qq; sudo apt-get install -y -qq minisign > /dev/null; }
key=$(mktemp)
trap 'rm -f "$key"' EXIT
# The key line alone is enough, however the secret was pasted.
{
  echo "untrusted comment: minisign secret key"
  printf '%s\n' "$MINISIGN_SECRET_KEY" | tr -d '\r' | sed 's/^[[:space:]]*//; s/[[:space:]]*$//' |
    grep -v '^untrusted comment:' | grep . | tail -n 1
} > "$key"
public=$(grep -o '"RW[^"]*"' "$(dirname "$0")/../crates/app/src/update_sig.rs" | tr -d '"')
for file in "$@"; do
  name=$(basename "$file")
  minisign -S -s "$key" -m "$file" -t "file:$name version:$version" > /dev/null
  # A key that isn't the one in kibaek would publish what no kibaek accepts.
  minisign -V -q -P "$public" -m "$file"
  echo "signed $name"
done
