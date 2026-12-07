#!/usr/bin/env bash
set -e

if [[ ${1-} == bash ]]; then
    exec "$@"
fi
if [[ ${1-} == puzzlebox ]]; then
    shift
fi
if [[ $# == 0 ]]; then
    set -- --help
fi
exec puzzlebox "$@"
