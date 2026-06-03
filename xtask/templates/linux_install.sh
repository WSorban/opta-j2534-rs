#!/usr/bin/env bash
set -euo pipefail

if [ "$(id -u)" != "0" ]; then
  echo "This installer must be run as root: sudo $0" >&2
  exit 1
fi

script_dir="$(cd "$(dirname "$\{BASH_SOURCE[0]}")" && pwd)"
lib_name="{lib_name}"
toml_name="{toml_name}"
api_dir="{api_dir}"

lib_dest="/usr/lib/passthru/$\{api_dir}"
toml_dest="/usr/share/passthru/$\{api_dir}/devices"

mkdir -p "$lib_dest" "$toml_dest"

cp "$script_dir/$lib_name" "$lib_dest/"
cp "$script_dir/$toml_name" "$toml_dest/"

echo "Installed $lib_name -> $lib_dest"
echo "Installed $toml_name -> $toml_dest"

echo "If your application uses PASSTHRU_LIBRARY_PATH, make sure /usr/lib/passthru/$\{api_dir} is included."
