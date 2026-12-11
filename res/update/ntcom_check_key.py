#!/usr/bin/env python3
"""Fail unless the ed25519 seed in $SEED matches UPDATE_PUBLIC_KEY in src/brand.rs (NTCOM)."""
import base64
import os
import re
import sys

from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric import ed25519

seed_b64 = os.environ.get("SEED", "").strip()
if not seed_b64:
    sys.exit("missing secret NTCOM_UPDATE_ED25519_SEED")
seed = base64.b64decode(seed_b64, validate=True)
if len(seed) != 32:
    sys.exit(f"seed must be 32 bytes, got {len(seed)}")
derived = ed25519.Ed25519PrivateKey.from_private_bytes(seed).public_key().public_bytes(
    serialization.Encoding.Raw, serialization.PublicFormat.Raw
)
source = open(sys.argv[1], encoding="utf-8").read()
m = re.search(r"UPDATE_PUBLIC_KEY: \[u8; 32\] = \[([^\]]+)\]", source)
if not m:
    sys.exit("UPDATE_PUBLIC_KEY not found")
expected = bytes(int(x) for x in m.group(1).replace("\n", " ").split(",") if x.strip())
if derived != expected:
    sys.exit("seed does NOT match UPDATE_PUBLIC_KEY")
print("OK: secret matches UPDATE_PUBLIC_KEY", base64.b64encode(expected).decode())
