#!/bin/sh
# Copy the package, and grade, into the folders that use them here.
#   sh sync.sh path/to/grade
cd "$(dirname "$0")" || exit 1
grade=${1:-../grade}
for place in tests examples; do
    mkdir -p "$place/rove_packages/evals" "$place/rove_packages/grade" || exit 1
    cp evals.rv "$place/rove_packages/evals/" || exit 1
    cp "$grade/grade.rv" "$grade/grade_files.h" "$place/rove_packages/grade/" || exit 1
done
