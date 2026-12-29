"""Procura dados do seu computador dentro dos instaladores da versão atual, antes de publicar.
Uso: python pacotes/confere.py"""
import getpass, io, re, struct, sys, tarfile, zipfile
from pathlib import Path

raiz = Path(__file__).resolve().parent.parent
versao = re.search(r'^version = "(.*)"', (raiz / "Cargo.toml").read_text("utf-8"), re.M)[1]
casa, usuario = str(Path.home()), getpass.getuser()
alvos = {casa, casa.replace("\\", "/"), f"\\Users\\{usuario}", f"/Users/{usuario}", f"/home/{usuario}", str(raiz)}
alvos = {t.encode(c).lower() for t in alvos if len(t) > 5 for c in ("utf-8", "utf-16-le")}
achados = 0


def olha(nome, dados):
    global achados
    baixo = dados.lower()
    n = sum(baixo.count(a) for a in alvos)
    if n:
        achados += n
        print(f"  ATENÇÃO: {nome} tem {n} trechos com o caminho do seu usuário")
    if dados[:4] == b"PK\x03\x04":
        with zipfile.ZipFile(io.BytesIO(dados)) as z:
            for i in z.namelist():
                olha(f"{nome} > {i}", z.read(i))
    elif dados[:2] == b"\x1f\x8b" or dados[:6] == b"\xfd7zXZ\0":
        with tarfile.open(fileobj=io.BytesIO(dados)) as t:
            donos = 0
            for i in t:
                if i.isfile():
                    olha(f"{nome} > {i.name}", t.extractfile(i).read())
                donos += usuario in (i.uname, i.gname)
            if donos and usuario != "root":
                achados += donos
                print(f"  ATENÇÃO: {nome} guarda seu usuário como dono de {donos} arquivos")
    elif dados[-8:] == b"PRELUDE1":  # instalador do Windows: programa + pacote
        n = struct.unpack("<Q", dados[-16:-8])[0]
        olha(f"{nome} > pacote", dados[-16 - n:-16])


arquivos = [a for a in sorted((raiz / "entrega").glob("*")) if versao in a.name and a.suffix != ".flatpak"]
if not arquivos:
    sys.exit(f"Nenhum instalador da versão {versao} em entrega/.")
for a in arquivos:
    print(a.name)
    olha(a.name, a.read_bytes())
print("\nNada pessoal encontrado." if not achados else "\nNão publique: gere os instaladores de novo.")
sys.exit(1 if achados else 0)
