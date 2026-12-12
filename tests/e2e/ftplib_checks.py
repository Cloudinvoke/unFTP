"""Protocol assertions using the standard Python FTP clients."""
import ftplib
import io
import ssl
import sys

PORT = int(sys.argv[1])
PAYLOAD = b"real FTP client interoperability\n"


def connect(secure):
    client = (
        ftplib.FTP_TLS(context=ssl.create_default_context(cafile="ca.pem"))
        if secure
        else ftplib.FTP()
    )
    client.connect("127.0.0.1", PORT, timeout=8)
    return client


def reject(code, fn, *args):
    try:
        fn(*args)
    except ftplib.error_perm as error:
        assert str(error).startswith(f"{code} "), error
        print(error, file=sys.stderr)
    else:
        raise AssertionError(f"Expected {code} from {fn.__name__}{args!r}")


def commands():
    for secure in (False, True):
        with connect(secure) as ftp:
            ftp.login()
            if secure:
                ftp.prot_p()
            ftp.mkd("directory")
            ftp.cwd("directory")
            ftp.storbinary("STOR original", io.BytesIO(b"hello"))
            ftp.storbinary("APPE original", io.BytesIO(b" world"))
            assert ftp.size("original") == 11
            assert "original" in ftp.nlst()
            assert any(name == "original" for name, _ in ftp.mlsd())
            ftp.rename("original", "renamed")
            data = bytearray()
            ftp.retrbinary("RETR renamed", data.extend, rest=6)
            assert data == b"world", data
            ftp.delete("renamed")
            ftp.cwd("..")
            ftp.rmd("directory")
            if secure:
                ftp.prot_c()
                assert ftp.ccc().startswith("200")
                data = bytearray()
                ftp.retrbinary("RETR payload", data.extend)
                assert data == PAYLOAD
                for command in ("PBSZ 0", "PROT C", "PROT P"):
                    reject(503, ftp.sendcmd, command)
                reject(534, ftp.sendcmd, "AUTH TLS")
            ftp.quit()


def policy(mode):
    for user, password in (("test", "password"), ("anonymous", "test")):
        required = mode == "all" or (mode == "accounts" and user != "anonymous")
        with connect(False) as ftp:
            if required:
                reject(534, ftp.login, user, password)
            else:
                assert ftp.login(user, password).startswith("230")
        with connect(True) as ftp:
            reject(530, ftp.login, user, "wrong")
        with connect(True) as ftp:
            assert ftp.login(user, password).startswith("230")
            ftp.prot_c()
            if required:
                reject(534, ftp.sendcmd, "CCC")
                reject(534, ftp.retrbinary, "RETR payload", lambda _: None)
            else:
                assert ftp.ccc().startswith("200")
                data = bytearray()
                ftp.retrbinary("RETR payload", data.extend)
                assert data == PAYLOAD
            ftp.quit()


def http_user_details():
    with connect(False) as ftp:
        assert ftp.login("alice+qa", "password").startswith("230 ")
        data = bytearray()
        assert ftp.retrbinary("RETR payload", data.extend).startswith("226 ")
        assert data == b"alice's payload", data
        reject(550, ftp.mkd, "denied")
        ftp.quit()

    for user in ("disabled", "missing"):
        with connect(False) as ftp:
            reject(530, ftp.login, user, "password")


if sys.argv[2] == "commands":
    commands()
elif sys.argv[2] == "http-user-details":
    http_user_details()
elif sys.argv[2] == "policy":
    policy(sys.argv[3])
else:
    raise ValueError(f"Unknown ftplib scenario {sys.argv[2]!r}")
