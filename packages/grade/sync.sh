#!/bin/sh
# Copy the package into the folders that use it here.
cd "$(dirname "$0")" || exit 1
for place in tests compare examples/fraction examples/program examples/serve; do
    mkdir -p "$place/rove_packages/grade" && cp grade.rv grade_files.h "$place/rove_packages/grade/" || exit 1
done
