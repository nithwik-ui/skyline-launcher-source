"""Build Fenek's source-provided compatibility helpers before a clean Rust build.
These are launcher utilities, not Minecraft game jars or game assets.
"""
from pathlib import Path
import argparse
import shutil
import struct
import subprocess
import tempfile
import zipfile

root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--javac', default=shutil.which('javac'))
args = parser.parse_args()
if not args.javac:
    raise SystemExit('Install a JDK with javac, or pass --javac PATH. The game client itself remains Rust.')
scratch = root / '.local/java-helper-build'
scratch.mkdir(parents=True, exist_ok=True)
for kind in ['compat-agent', 'legacy-tweaker']:
    source = root / 'java' / kind
    with tempfile.TemporaryDirectory(prefix=kind+'-', dir=scratch) as temporary:
        work = Path(temporary).resolve()
        assert work.is_relative_to(scratch.resolve())
        classes = work / 'classes'; classes.mkdir()
        def compile_folder(folder, output, classpath=None):
            files = sorted(folder.rglob('*.java'))
            argument_file = work / ('javac-'+folder.name+'.txt')
            argument_file.write_text('\n'.join('"'+file.resolve().as_posix()+'"' for file in files), encoding='utf-8')
            command = [args.javac, '--release','8','-encoding','UTF-8','-Xlint:all,-options','-Werror','-d',str(output)]
            if classpath: command.extend(['-cp',str(classpath)])
            subprocess.run(command+['@'+str(argument_file)], check=True)
        if kind == 'legacy-tweaker':
            stubs=work/'stubs'; stubs.mkdir(); compile_folder(source/'stubs',stubs)
            compile_folder(source/'src',classes,stubs)
            for file in classes.rglob('*.class'):
                data=bytearray(file.read_bytes())
                if data[:4] != b'\xca\xfe\xba\xbe' or struct.unpack('>H',data[6:8])[0] != 52: raise RuntimeError('Unexpected Java helper class version')
                data[6:8]=struct.pack('>H',51); file.write_bytes(data)
        else:
            compile_folder(source/'src',classes)
            (classes/'META-INF').mkdir()
            (classes/'META-INF/MANIFEST.MF').write_bytes(b'Manifest-Version: 1.0\r\nPremain-Class: to.fenek.compat.Agent\r\nCan-Retransform-Classes: true\r\n\r\n')
        with zipfile.ZipFile(source/(kind+'.jar'),'w',compression=zipfile.ZIP_DEFLATED,compresslevel=6) as archive:
            for file in sorted(classes.rglob('*')):
                if not file.is_file(): continue
                name=file.relative_to(classes).as_posix()
                if not name.startswith(('to/','META-INF/')): raise RuntimeError('Unexpected content in launcher helper')
                entry=zipfile.ZipInfo(name,date_time=(2026,1,1,0,0,0)); entry.compress_type=zipfile.ZIP_DEFLATED
                archive.writestr(entry,file.read_bytes())
        print('Built source-provided launcher helper:',kind,flush=True)
