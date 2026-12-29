"""Prepare a fully synthetic, independent pinned engine, then exercise its public contract."""
import json,sys,subprocess,shutil,tempfile,os,hashlib
from pathlib import Path
from xml.etree import ElementTree as ET

def prepare():
    here=Path(__file__).resolve().parents[1]
    root=Path(tempfile.mkdtemp(prefix="suseng-fixture-"))/"engine"
    shutil.copytree(here/"tests/fixture",root,ignore=shutil.ignore_patterns("node_modules",".build"))
    project=root/"content/published/assets/projects"
    project.mkdir(parents=True)
    shutil.copy2(here/"docs/assets/schedule.png",project/"publishing-workbench.png")
    if os.name=='nt':
        npm=shutil.which('npm.cmd')
    else:
        npm=shutil.which('npm')
    subprocess.run([npm,'ci','--ignore-scripts','--no-audit','--prefer-offline'],check=True,cwd=root)
    env={k:os.environ[k] for k in ("PATH","TEMP","TMP","SystemRoot","ComSpec","HOME","USERPROFILE") if k in os.environ}
    env.update(GIT_CONFIG_NOSYSTEM="1",GIT_CONFIG_GLOBAL=os.devnull,GIT_ALLOW_PROTOCOL="file",GIT_TERMINAL_PROMPT="0")
    def git(*args):
        return subprocess.check_output(["git","-c","core.autocrlf=false","-c","user.name=Fixture","-c","user.email=test@example.invalid",*args],cwd=root,env=env).strip()
    git("init","-q")
    git("add",".")
    git("commit","-qm","Isolated synthetic editorial site")
    assert not git("remote")
    pos=root/"content/published/posts/tide.md"
    orig=pos.read_bytes()
    def build(key,ok=True):
        out=".build/"+key
        result=subprocess.run(["node","scripts/build-static.mjs","--source","content","--output-dir",out],cwd=root,env=env,capture_output=True)
        assert (result.returncode==0)==ok,key
        if not ok:return
        directory=root/out
        data={p.relative_to(directory).as_posix():p.read_bytes() for p in directory.rglob("*") if p.is_file()}
        assert set(data)=={"writing/tide/index.html","writing/tide-zh/index.html","collections/shore/index.html","index.html","rss.xml"}
        assert b"<strong>breakwater</strong>" in data['writing/tide/index.html']
        assert data["index.html"].find(b'tide-zh/')<data["index.html"].find(b'tide/')
        assert [item.text for item in ET.fromstring(data["rss.xml"]).findall("channel/item/link")]==["https://example.invalid/writing/tide-zh/","https://example.invalid/writing/tide/"]
        assert not any(b'CANARY' in b for b in data.values())
        return {k:hashlib.sha256(b).hexdigest() for k,b in data.items()}
    before=build('baseline')
    pos.write_bytes(orig+b"\nRevised text.\n")
    revised=build('revised')
    assert revised['writing/tide/index.html']!=before['writing/tide/index.html']
    assert revised['rss.xml']==before['rss.xml']
    pos.write_bytes(orig+b"\n[missing](/no-such-page/)\n")
    build('link-error',False)
    pos.write_bytes(orig.replace(b'status: published',b'status: private'))
    build('private',False)
    for key,flag in [('visibility','visibility: private'),('boolean','private: true'),('draft','draft: true')]:
        pos.write_bytes(orig.replace(b'status: published',b'status: published\n'+flag.encode()))
        build(key,False)
    pos.write_bytes(orig)
    contract=root/'contract.json'
    initial=contract.read_bytes()
    config=json.loads(initial)
    config['directories']['drafts']='published'
    contract.write_text(json.dumps(config))
    build('boundary',False)
    contract.write_bytes(initial)
    assert before==build('restore')
    assert not git("status","--porcelain")
    print('Two editions, recent by first date, collection, Markdown, RSS, every link, canaries, private and directory refusals, revision and rollback passed')
    print('revision',git('rev-parse','HEAD').decode())
    return root

if __name__=='__main__':
    engine=prepare()
    if len(sys.argv)>1:Path(sys.argv[1]).write_text(str(engine),encoding='utf8')
