"""Prints the current TOTP code (RFC 6238, SHA-1, 6 digits, 30 s) for a base32 secret: totp.py SECRET [offset-steps]"""
import base64, hmac, struct, sys, time

secret, offset = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 0
mac = hmac.digest(base64.b32decode(secret), struct.pack(">Q", int(time.time()) // 30 + offset), "sha1")
i = mac[-1] & 15
print(f"{(struct.unpack('>I', mac[i:i + 4])[0] & 0x7FFFFFFF) % 1_000_000:06d}")
