#!/usr/bin/env python3
"""Run the actual unFTP binary with OpenLDAP and lftp, cleaning up the fixture."""
import os
from pathlib import Path
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
IMAGE = "unftp-ldap-e2e:local"


def run(*args, **kwargs):
    return subprocess.run(args, check=True, **kwargs)


def output(*args):
    return subprocess.check_output(args, text=True).strip()


run("docker", "info", stdout=subprocess.DEVNULL)
run(os.environ.get("UNFTP_E2E_LFTP", "lftp"), "--version", stdout=subprocess.DEVNULL)
run(os.environ.get("UNFTP_E2E_OPENSSL", "openssl"), "version", stdout=subprocess.DEVNULL)
containers = []
try:
    for role in ["authentication", "lookup"]:
        image = f"{IMAGE}-{role}"
        run("docker", "build", "--build-arg", f"LDAP_ROLE={role}", "-t", image, str(ROOT / "tests/e2e/ldap"))
        container = output("docker", "run", "--detach", "--rm", "-p", "127.0.0.1::1389", "-p", "127.0.0.1::1636", image)
        containers.append(container)
        base = "dc=example,dc=org" if role == "authentication" else "dc=accounts,dc=org"
        for attempt in range(100):
            ready = subprocess.run(
                ["docker", "exec", container, "ldapsearch", "-x", "-H", "ldap://127.0.0.1:1389", "-b", base, "-s", "base"],
                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
            )
            if ready.returncode == 0:
                break
            time.sleep(0.1)
        else:
            run("docker", "logs", container)
            raise RuntimeError(f"{role} LDAP fixture did not become ready")
    with tempfile.TemporaryDirectory(prefix="unftp-ldap-fixture-") as temp:
        env = os.environ.copy()
        for index, prefix in [(0, "LDAP_TEST"), (1, "LDAP_LOOKUP_TEST")]:
            container = containers[index]
            ca = str(Path(temp) / f"ca-{index}.pem")
            run("docker", "cp", f"{container}:/fixtures/certs/ca.pem", ca)
            env[f"{prefix}_URL"] = "ldap://" + output("docker", "port", container, "1389/tcp")
            env[f"{prefix}_LDAPS_URL"] = "ldaps://" + output("docker", "port", container, "1636/tcp")
            env[f"{prefix}_CA"] = ca
        # Run independent builds, not just an all-feature binary: otherwise Cargo
        # feature unification can hide an authentication/account-lookup coupling.
        for features in ["auth_ldap,usr_ldap,auth_jsonfile", "auth_ldap", "usr_ldap,auth_jsonfile"]:
            run("cargo", "test", "--locked", "--test", "e2e", "--no-default-features", "--features", features,
                "lftp_ldap_", "--", "--ignored", "--nocapture", cwd=ROOT, env=env)
finally:
    for container in containers:
        run("docker", "rm", "--force", container, stdout=subprocess.DEVNULL)
