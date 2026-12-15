// e2e client for the app terminal: opens the WebSocket, sizes the terminal,
// types the given line and prints everything the shell sends back until it
// closes. Prints "ERROR" when the socket does not open.
// usage: node terminal.mjs <ws url> <cookie header> <line> [origin]
const [url, cookie, line, origin] = process.argv.slice(2)
const headers = { Cookie: cookie, ...(origin && { Origin: origin }) }
const ws = new WebSocket(url, { headers })
ws.binaryType = 'arraybuffer'
let out = ''
let opened = false
ws.onopen = () => {
  opened = true
  ws.send(JSON.stringify({ rows: 31, cols: 97 }))
  setTimeout(() => ws.send(new TextEncoder().encode(line + '\r')), 500)
}
ws.onmessage = (e) => (out += new TextDecoder().decode(e.data))
ws.onerror = () => {}
ws.onclose = () => {
  process.stdout.write(opened ? out : 'ERROR')
  process.exit(0)
}
setTimeout(() => ws.close(), 15000)
