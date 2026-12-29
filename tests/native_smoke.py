"""Windows release WebView2 + real Tauri IPC + Rust HTTP smoke test.
Supply a disposable, trusted rhizomaybor checkout with npm ci completed for full acceptance.
Optional second path contains only public HTML files named en-example.html, zh-example.html, etc.
Without an engine, require a closed gate instead of reporting publication success.
Requires Python Playwright and a fresh application profile. No cloud requests.
The test saves a temporary local REST destination, then resets only its own profile.
"""
import json
import re
import os
import socket
import subprocess
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.request import urlopen
from playwright.sync_api import sync_playwright, expect

ROOT = Path(__file__).resolve().parents[1]
import tempfile
PROFILE_DIR=Path(tempfile.mkdtemp(prefix='workbench-native-v02-'))
PROFILE=PROFILE_DIR/'workbench.sqlite3'

payloads = []
class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass
    def do_HEAD(self):
        self.send_response(200)
        self.end_headers()
    def do_PUT(self):
        self.do_POST()
    def do_POST(self):
        payloads.append(json.loads(self.rfile.read(int(self.headers['Content-Length']))))
        data = json.dumps({'id':'native-smoke-42'}).encode()
        self.send_response(201)
        self.send_header('Content-Type','application/json')
        self.send_header('Content-Length',str(len(data)))
        self.end_headers()
        self.wfile.write(data)

server = ThreadingHTTPServer(('127.0.0.1',0),Handler)
threading.Thread(target=server.serve_forever,daemon=True).start()
with socket.socket() as s:
    s.bind(('127.0.0.1',0))
    debug_port=s.getsockname()[1]
env={**os.environ,'WEBVIEW2_USER_DATA_FOLDER':str(PROFILE_DIR/'webview'),'WORKBENCH_DATA_DIR':str(PROFILE_DIR),'WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS':f'--remote-debugging-port={debug_port} --remote-debugging-address=127.0.0.1'}
garden = PROFILE_DIR / 'synthetic-garden'
source = garden / 'content'
(source / 'published').mkdir(parents=True)
(garden / 'engine.lock.json').write_text(json.dumps({'repository':'styayur/digital-garden-engine'}))
(garden / 'site.config.ts').write_text('export default {url:"https://garden.invalid"}')
# Isolate executable ancestors as well as the working directory for discovery.
import shutil
import sys
engine=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else None
env.pop("WORKBENCH_GARDEN_ENGINE",None)
env.pop("WORKBENCH_GARDEN_NODE",None)
if engine:
    env["WORKBENCH_GARDEN_ENGINE"]=str(engine)
    env["WORKBENCH_GARDEN_NODE"]=shutil.which("node")
binaries = Path(os.environ.get('WORKBENCH_TEST_BIN', ROOT/'src-tauri/target/release')).resolve()
binary = PROFILE_DIR / 'app/bin/windows/release/suseng.exe'
binary.parent.mkdir(parents=True)
shutil.copy2(binaries/'suseng.exe',binary)
if (binaries/'WebView2Loader.dll').exists():
    shutil.copy2(binaries/'WebView2Loader.dll',binary.parent)
(source / 'drafts/posts').mkdir(parents=True)
config = PROFILE_DIR / 'agent.json'
sources={'demo':str(source)}
samples=[]
if len(sys.argv)>2:
    from public_corpus import project
    snapshot=PROFILE_DIR/'public-snapshot'
    samples=project(Path(sys.argv[2]),snapshot)
    sources['research']=str(snapshot)
config.write_text(json.dumps({'sources':sources}), encoding='utf8')
env['WORKBENCH_AGENT'] = str(config)
def agent(tool, **args):
    return json.loads(subprocess.check_output([binaries/'workbench-agent.exe',
                                               tool, json.dumps(args)], env=env, text=True))
plan = agent('propose_changes', source_id='demo', version='new', path='drafts/posts/native.md',
             body="""---
title: Native
slug: native
date: 2026-12-16
status: draft
description: Test
tags: []
---
NATIVE_DRAFT_TEST

[Garden](/writing/building-a-garden)
""")
startup=subprocess.STARTUPINFO()
startup.dwFlags |= subprocess.STARTF_USESHOWWINDOW
startup.wShowWindow=0
process=subprocess.Popen([str(binary)],cwd=PROFILE_DIR/'app',env=env,startupinfo=startup)
try:
    for _ in range(100):
        if process.poll() is not None:
            raise RuntimeError(f'Desktop exited during startup: {process.returncode}')
        try:
            with urlopen(f'http://127.0.0.1:{debug_port}/json/version',timeout=1) as r:
                if r.status==200: break
        except Exception:
            time.sleep(.2)
    else:
        raise RuntimeError('WebView2 debug endpoint not available')
    with sync_playwright() as p:
        browser=p.chromium.connect_over_cdp(f'http://127.0.0.1:{debug_port}')
        page=browser.contexts[0].pages[0]
        page.wait_for_load_state('networkidle')
        errors=[]
        page.on('pageerror',lambda e:errors.append(str(e)))
        page.get_by_label("菜单").click()
        page.get_by_text("Editor · 高级编辑与导入").click()
        expect(page.get_by_role('heading',name='Editor' ,exact=True)).to_be_visible()
        expect(page.frame_locator('iframe').get_by_role('heading', name='写作从这里开始')).to_be_visible()
        (ROOT/'test-results').mkdir(exist_ok=True)
        page.screenshot(path=str(ROOT/'test-results/atelier-editor.png'))
        page.get_by_label('正文 Markdown').fill('# Draft\n\n<script>throw 1</script>![remote](https://example.invalid/a.png)')
        expect(page.frame_locator('iframe').get_by_role('heading',name='Draft')).to_be_visible()
        assert page.frame_locator('iframe').locator('script,img').count()==0
        page.get_by_label('文章标题').fill('Native smoke article')
        page.get_by_label('正文 Markdown').fill('# Native title\n\n**真实 Rust 转换**')
        page.get_by_role('button',name='保存本地',exact=True).click()
        expect(page.get_by_text('已保存到本机')).to_be_visible()
        # Local image preview and stable source-file reimport use real Rust IPC.
        import base64
        image=PROFILE_DIR/'preview.png'
        image.write_bytes(base64.b64decode('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aR1sAAAAASUVORK5CYII='))
        local=page.evaluate("() => window.__TAURI_INTERNALS__.invoke('load_workspace')")['content']
        local['body']='![local]('+image.as_posix()+')'
        preview=page.evaluate("c => window.__TAURI_INTERNALS__.invoke('preview',{content:c,id:null})",local)
        assert 'data:image/png;base64,' in preview['html'],preview
        source=PROFILE_DIR/'source.md';source.write_text('# Source\n\nImported',encoding='utf-8')
        first=page.evaluate("v=>window.__TAURI_INTERNALS__.invoke('import_file',v)",{'path':str(source),'content':local})
        local['article_id']='142af0ae-87b0-4e0b-91a4-d7ed11d9c8d9'
        second=page.evaluate("v=>window.__TAURI_INTERNALS__.invoke('import_file',v)",{'path':str(source),'content':local})
        assert first['article_id']==second['article_id']
        gardens=page.evaluate("()=>window.__TAURI_INTERNALS__.invoke('detect_gardens')")
        assert any(g['label']=='https://garden.invalid' and Path(g['config']['repository_path'])==garden for g in gardens),gardens
        page.get_by_role('button',name='Extensions',exact=True).click()
        generic=page.locator('section.extension').filter(has=page.get_by_role('heading',name='Generic REST v0.2.1'))
        generic.get_by_label('Update endpoint（可选，{{remote_id}}）').fill(f'http://127.0.0.1:{server.server_port}/articles/{{{{remote_id}}}}')
        generic.get_by_label(re.compile(r'^Endpoint')).fill(f'http://127.0.0.1:{server.server_port}/articles')
        generic.get_by_role('button',name='保存配置',exact=True).click()
        expect(page.get_by_text('配置已保存，请重新测试连接')).to_be_visible()
        generic.get_by_role('button',name='测试已保存的连接',exact=True).click()
        expect(generic.get_by_text('已连接',exact=True)).to_be_visible()
        page.get_by_role('button',name='Preview',exact=True).click()
        expect(page.frame_locator('iframe').get_by_role('heading',name='Native title')).to_be_visible()
        page.get_by_role('button',name='Publish',exact=True).click()
        page.get_by_label('选择 Generic REST',exact=True).check()
        page.get_by_role('button',name='执行所选操作',exact=True).click()
        expect(page.locator('.targets').get_by_text('create · success',exact=True)).to_be_visible()
        assert len(payloads)==1,payloads
        assert payloads[0]['title']=='Native smoke article'
        assert payloads[0]['action']=='createDraft'
        assert '<strong>真实 Rust 转换</strong>' in payloads[0]['content']
        publication=page.evaluate("() => window.__TAURI_INTERNALS__.invoke('publication_state',{articleId:document.querySelector('.publish-summary small').textContent})")
        assert publication['jobs'][0]['receipt']['id']=='native-smoke-42'
        # The binary must include transform version in its immutable content hash.
        import hashlib
        job=publication['jobs'][0]
        ws=page.evaluate("()=>window.__TAURI_INTERNALS__.invoke('load_workspace')")
        material={'content':job['content'],'action':job['action'],'transform_version':'0.2.1','assets':[],'config':ws['extensions']['generic-rest']}
        assert job['content_hash']==hashlib.sha256(json.dumps(material,ensure_ascii=False,sort_keys=True,separators=(',',':')).encode()).hexdigest()

        page.get_by_role('button',name='Editor',exact=True).click()
        page.get_by_label('正文 Markdown').fill('# Native title\n\nUpdated through the same mapping')
        page.get_by_role('button',name='Publish',exact=True).click()
        page.get_by_label('选择 Generic REST',exact=True).check()
        page.get_by_role('button',name='执行所选操作',exact=True).click()
        expect(page.locator('.targets').get_by_text('update · success',exact=True)).to_be_visible()
        assert len(payloads)==2,payloads
        assert payloads[1]['action']=='update'
        import sqlite3
        with sqlite3.connect(PROFILE) as db:
            assert db.execute('SELECT count(*) FROM remote_mappings').fetchone()[0]==1
            assert db.execute('SELECT count(*) FROM publish_jobs').fetchone()[0]==2
            saved=json.loads(db.execute("SELECT value FROM settings WHERE key='workspace'").fetchone()[0])
            assert 'token' not in saved['extensions']['generic-rest']
            assert 'headers' not in saved['extensions']['generic-rest']
        assert not errors,errors
        (ROOT/'test-results').mkdir(exist_ok=True)
        page.screenshot(path=str(ROOT/'test-results/native-publish.png'),full_page=True)
        print('Native smoke passed: release startup, real IPC, content persistence, Rust HTML preview, schema config, HEAD connection, REST draft request, create → update mapping, SQLite journal, no credential fields on disk')
        page.get_by_role('button', name='Agent', exact=True).click()
        page.get_by_text('刷新任务与资产').click()
        page.get_by_text('pending · drafts/posts/native.md').click()
        expect(page.locator('pre')).to_contain_text('+NATIVE_DRAFT_TEST')
        page.screenshot(path=str(ROOT/'test-results/atelier-review.png'),full_page=True)
        page.get_by_text('批准此草稿').click()
        expect(page.get_by_text('approved · drafts/posts/native.md')).to_be_visible()
        assert agent('execute_plan', plan_id=plan['plan_id'])['state']=='completed'
        assert 'NATIVE_DRAFT_TEST' in (garden/'content/drafts/posts/native.md').read_text()
        print('Agent desktop diff, approval and CLI execution passed')
        target=PROFILE_DIR/'isolated-publication'
        target.mkdir()
        subprocess.run(['git','init','--quiet'],cwd=target,check=True)
        node='node'
        if engine:
            assert subprocess.check_output(['git','rev-parse','HEAD'],text=True,cwd=engine).strip()=='5eca6bd38eca83bba30a3ebeb957695da92278f9'
            shutil.copytree(engine/'examples/content',target/'content')
            if samples:
                for slug in samples:
                    rel=Path('published/posts')/(slug+'.md')
                    assert not (target/'content'/rel).exists()
                    shutil.copy2(snapshot/rel,target/'content'/rel)
                catalog=agent('search_assets',query='Public archive',source_id='research')
                assert sorted(Path(a['path']).stem for a in catalog)==sorted(samples)
                print('Authorized corpus search',len(catalog))
            subprocess.run(['git','add','content'],cwd=target,check=True)
        (target/'.keep').touch()
        subprocess.run(['git','add','.keep'],cwd=target,check=True)
        subprocess.run(['git','-c','user.name=Fixture','-c','user.email=test@example.invalid',
                        'commit','-qm','baseline'],cwd=target,check=True)
        page.evaluate("config=>window.__TAURI_INTERNALS__.invoke('save_config',{id:'git-content',config,clearSecrets:[]})",
                      {'repository_path':str(target),'profile':'Digital Garden Engine','auto_commit':'false','auto_push':'false'})
        page.get_by_text('刷新任务与资产').click()
        page.get_by_text('completed · drafts/posts/native.md').click()
        def preflight():
            return page.evaluate("""planId=>window.__TAURI_INTERNALS__.invoke('garden_publication',
                {planId,confirmation:null,issued:null}).catch(e=>e.code)""",plan['plan_id'])
        published=target/'content/published/posts/native.md'
        if not engine:
            assert preflight()=='garden_setup' and not published.exists()
            print('Missing engine blocked authorization. Full publication NOT_VERIFIED')
            browser.close()
            sys.exit(0)
        essay=target/'content/published/posts/building-a-garden.mdx'
        clean=essay.read_bytes()
        def commit_fixture(data):
            essay.write_bytes(data)
            subprocess.run(['git','-c','user.name=Fixture','-c','user.email=test@example.invalid',
                            'commit','-qam','test link'],cwd=target,check=True)
        commit_fixture(clean+b'\n\n[missing](/no-such-route-031)\n')
        subprocess.run([node,'scripts/stage-content.mjs','--source',target/'content',
                        '--output','.build/negative/staged'],cwd=engine,check=True)
        assert preflight()=='garden_build' and not published.exists()
        with sqlite3.connect(PROFILE) as db:
            assert db.execute('SELECT count(*) FROM publish_jobs WHERE job_id=?',[plan['plan_id']]).fetchone()[0]==0
        print('Staging succeeded, broken export rejected before authorization and job creation')
        commit_fixture(clean)
        page.get_by_text('核对出版稿与任务状态').click()
        authorize=page.get_by_text('授权将此版本写入本地发布目录')
        expect(authorize).to_be_visible(timeout=240000)
        published=target/'content/published/posts/native.md'
        assert not published.exists()
        page.get_by_text('查看构建页面 · 安全阅读版').click()
        expect(page.frame_locator('iframe').locator('body')).to_contain_text('NATIVE_DRAFT_TEST')
        assert page.frame_locator('iframe').locator('script,style[src],a[href],img,form').count()==0
        page.locator('iframe').screenshot(path=str(ROOT/'test-results/atelier-export.png'))
        denied=page.evaluate("""async planId=>{
          try {await window.__TAURI_INTERNALS__.invoke('garden_publication',{planId,confirmation:'invalid',issued:0})}
          catch(e){return e.code}
        }""",plan['plan_id'])
        assert denied=='conflict' and not published.exists()
        preview=preflight()
        assert len(preview['artifact'])==64
        assert not published.exists()
        with (target/'.git/info/exclude').open('a') as f:
            f.write('\n/content/published/assets/stale.svg\n')
        stale=target/'content/published/assets/stale.svg'
        stale.write_text('<svg/>')
        code=page.evaluate("""args=>window.__TAURI_INTERNALS__.invoke('garden_publication',args)
                                .catch(e=>e.code)""",
            dict(planId=plan['plan_id'],confirmation=preview['confirmation'],issued=preview['issued']))
        assert code=='conflict' and not published.exists()
        stale.unlink()
        print('Ignored input change invalidated genuine build confirmation')
        authorize.click()
        expect(page.get_by_text('出版任务 · success')).to_be_visible(timeout=20000)
        assert 'NATIVE_DRAFT_TEST' in published.read_text(encoding='utf8')
        page.get_by_text('核对出版稿与任务状态').click()
        expect(page.get_by_text('出版凭证')).to_be_visible()
        with sqlite3.connect(PROFILE) as db:
            job=json.loads(db.execute('SELECT job_json FROM publish_jobs WHERE job_id=?',
                                      [plan['plan_id']]).fetchone()[0])
            assert job['status']=='success' and job['receipt']
            proof=job['content']['metadata']['_garden_gate']
            assert proof['plan']==plan['plan_id'] and len(proof['artifact'])==64
            print('Durable gate proof',proof['artifact'])
        assert not errors,errors
        assert published.read_bytes()==preview['document'].encode()
        print('Separate desktop publication, invalid grant denial and linked Git receipt passed')
        # Recovery fixture. Use normal Win32 sharing to hold the destination through the first rename.
        dest=garden/'content/drafts/posts/native.md'
        updated=dest.read_text(encoding='utf8')+'\nUpdated recovery fixture\n'
        next_plan=agent('propose_changes',source_id='demo',path='drafts/posts/native.md',
                        version=hashlib.sha256(dest.read_bytes()).hexdigest(),body=updated)
        pid=next_plan['plan_id']
        page.get_by_text('刷新任务与资产').click()
        page.get_by_text('pending · drafts/posts/native.md').click()
        expect(page.locator('pre')).to_contain_text('+Updated recovery fixture')
        page.get_by_text('批准此草稿').click()
        expect(page.get_by_text('approved · drafts/posts/native.md')).to_be_visible()
        cli=binaries/'workbench-agent.exe'
        with dest.open('rb'):
            result=subprocess.run([cli,'execute_plan',json.dumps({'plan_id':pid})],env=env,capture_output=True)
            assert result.returncode!=0,result.stdout
        assert agent('get_job_status',plan_id=pid)['state']=='writing'
        with sqlite3.connect(config.with_suffix('.agent.sqlite3')) as reader:
            reader.execute('BEGIN')
            assert reader.execute('SELECT state FROM plans WHERE id=?',[pid]).fetchone()[0]=='writing'
            writer=subprocess.Popen([cli,'resume_job',json.dumps({'plan_id':pid})],env=env,stdout=subprocess.PIPE)
            for tick in range(250):
                if dest.read_text(encoding='utf8')==updated:break
                time.sleep(.01)
            assert dest.read_text(encoding='utf8')==updated and writer.poll() is None
            writer.kill()
            writer.wait()
            print('Killed writer after replacement while SQLite reader blocked commit',writer.returncode)
        written=dest.stat().st_mtime_ns
        assert agent('get_job_status',plan_id=pid)['state']=='writing'
        assert agent('resume_job',plan_id=pid)['state']=='completed'
        assert dest.stat().st_mtime_ns==written
        print('Restart acknowledged matching receipt without rewriting the file')
        for suffix in ['LEFT','RIGHT']:
            client=agent('propose_changes',source_id='demo',path='drafts/posts/native.md',
                         version=hashlib.sha256(dest.read_bytes()).hexdigest(),body=updated+suffix)
            if suffix=='LEFT':ids=[]
            ids.append(client['plan_id'])
            page.get_by_text('刷新任务与资产').click()
            page.get_by_text('pending · drafts/posts/native.md').click()
            expect(page.locator('pre')).to_contain_text('+'+suffix)
            page.get_by_text('批准此草稿').click()
            expect(page.get_by_text('pending · drafts/posts/native.md')).to_have_count(0)
            expect(page.get_by_text('approved · drafts/posts/native.md')).to_have_count(len(ids))
        children=[subprocess.Popen([cli,'execute_plan',json.dumps({'plan_id':x})],env=env,stdout=subprocess.PIPE) for x in ids]
        results=[json.loads(child.communicate(timeout=15)[0]) for child in children]
        statuses=sorted([x.get('state',x.get('error',{}).get('code')) for x in results])
        assert statuses==['completed','conflict'],statuses
        assert dest.read_text(encoding='utf8') in [updated+'LEFT',updated+'RIGHT']
        print('Two simultaneous approved clients',statuses)
        page.get_by_text('刷新任务与资产').click()
        page.locator('summary').filter(has_text='内容资产').click()
        page.get_by_label('检索全文').fill('Updated recovery')
        page.get_by_role('button',name='检索',exact=True).click()
        expect(page.get_by_text('1 条匹配')).to_be_visible()
        page.locator('.asset button').first.click()
        editor=page.get_by_label('修订草稿')
        current=editor.input_value()
        revision=current+'\nHuman follow-up'
        editor.fill(revision)
        page.get_by_text('提交修订供审核').click()
        expect(page.locator('article pre')).to_contain_text('+Human follow-up')
        assert dest.read_text(encoding='utf8')==current
        ctx=agent('article_context',asset_id=agent('list_assets')[0]['asset_id'])
        assert ctx['checkpoints'][0]['state']=='pending'
        follow=ctx['checkpoints'][0]['plan_id']
        assert agent('inspect_plan',plan_id=follow)['plan']['after']==revision
        page.get_by_text('批准此草稿').click()
        expect(page.get_by_text('approved · drafts/posts/native.md')).to_have_count(1)
        assert agent('execute_plan',plan_id=follow)['state']=='completed'
        assert dest.read_text(encoding='utf8')==revision
        assert not errors,errors
        print('Desktop search, human revision, independent approval and agent continuation passed')
        page.get_by_text('从 Editor 创建独立草稿',exact=False).click()
        page.get_by_label('授权来源').select_option(label='demo')
        page.once('dialog', lambda d: d.accept())
        page.get_by_text('创建草稿提案').click()
        expect(page.locator('article pre')).to_contain_text('Updated through the same mapping')
        assert not (garden/'content/drafts/posts/one-story-many-destinations.md').exists()
        print('Explicit Editor handoff pending only')
        browser.close()
        if engine:
            subprocess.run([node,'scripts/build-public.mjs','--source',target/'content'],cwd=engine,check=True,
                           env=dict(os.environ,NEXT_TELEMETRY_DISABLED='1'))
            html=(engine/'out/writing/native/index.html').read_text(encoding='utf8')
            assert 'NATIVE_DRAFT_TEST' in html and '/writing/building-a-garden' in html
            assert (engine/'out/garden-assets/leaf.svg').read_bytes()==(target/'content/published/assets/leaf.svg').read_bytes()
            for slug in samples:
                exported=engine/'out/writing'/slug/'index.html'
                assert exported.is_file() and exported.stat().st_size>0
            print('Public snapshot pages rendered',len(samples))
            print('Rendered article, internal link and existing published SVG verified')
finally:
    process.terminate()
    process.wait(timeout=15)
    server.shutdown()
    print(f'Isolated native test profile: {PROFILE_DIR}')
