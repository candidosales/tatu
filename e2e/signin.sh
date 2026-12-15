# Sourced by the e2e scripts. signin <jar> <base-url> <email> <password> -> status of the code step.
# First sign-in enrolls: the secret comes back from the password step and is kept in <jar>.secret.
signin() {
  local s
  s=$(curl -s -b "$1" -c "$1" -X POST "$2/api/session" -H 'Content-Type: application/json' \
    -d "{\"email\":\"$3\",\"password\":\"$4\"}")
  [[ $(jq -r .step <<<"$s") == enroll ]] && jq -r .secret <<<"$s" >"$1.secret"
  curl -s -o /dev/null -w '%{http_code}' -b "$1" -c "$1" -X POST "$2/api/session/totp" \
    -H 'Content-Type: application/json' \
    -d "{\"code\":\"$(python3 "$(dirname "${BASH_SOURCE[0]}")/totp.py" "$(cat "$1.secret")")\"}"
}

# browser_signin <base-url> <email> <password>: signs agent-browser in, enrolling from the secret on the page.
browser_signin() {
  agent-browser open "$1/login" >/dev/null
  agent-browser wait 'input[type=email]' >/dev/null
  agent-browser fill 'input[type=email]' "$2" >/dev/null
  agent-browser fill 'input[type=password]' "$3" >/dev/null
  agent-browser press Enter >/dev/null
  agent-browser wait 'input[name=code]' >/dev/null
  agent-browser get text 'p.font-mono' | tr -d ' ' >"$WORK/browser.secret"
  agent-browser fill 'input[name=code]' "$(python3 "$(dirname "${BASH_SOURCE[0]}")/totp.py" "$(cat "$WORK/browser.secret")")" >/dev/null
  agent-browser wait --fn "location.pathname === '/'" >/dev/null
}
