#!/bin/bash
# Publishes a log (and any pictures) as a check run, readable through the API.
#   ci-report.sh NAME LOG [FILE...]
name=$1 log=$2; shift 2
sha=${REPORT_SHA:-$GITHUB_SHA}
{
  for f in "$@"; do
    [ -f "$f" ] || continue
    base64 -w0 "$f" > /tmp/b64
    jq -n --rawfile c /tmp/b64 '{content:$c,encoding:"base64"}' > /tmp/blob.json
    echo "blob $(gh api -X POST "repos/$GITHUB_REPOSITORY/git/blobs" --input /tmp/blob.json --jq .sha) $f"
  done
  grep -E -A14 '^(error|warning: unused)|panicked at|FAILED|test result' "$log" | head -c 30000
  echo; echo "--- tail"; tail -c 12000 "$log"
} | iconv -c -f utf8 -t utf8 | tr -d '\000' | head -c 60000 > /tmp/report.txt
jq -n --arg n "$name-report" --arg s "$sha" --rawfile t /tmp/report.txt '{name:$n,head_sha:$s,status:"completed",conclusion:"neutral",output:{title:$n,summary:"log",text:$t}}' |
  gh api -X POST "repos/$GITHUB_REPOSITORY/check-runs" --input - >/dev/null
