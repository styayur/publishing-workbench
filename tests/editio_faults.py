"""Explicit v0.4.2 SQLite state, crash, upgrade and failure containment."""
from pathlib import Path
import os,sys,json,tempfile,sqlite3,shutil,subprocess,hashlib
from editio_native import desktop

def git(path,*args):
    return subprocess.check_output(['git','-c','user.email=test@example.invalid','-c','user.name=Fixture','-c','core.autocrlf=false',*args],cwd=path,stderr=subprocess.PIPE).strip()

def invoke(p,name,**args):
    return p.evaluate('([op,data])=>window.__TAURI_INTERNALS__.invoke(op,data).catch(e=>({failure:e.code}))',[name,args])

def run(old,new):
    base=Path(tempfile.mkdtemp(prefix='suseng-fault-'))
    env={**os.environ,'GIT_CONFIG_GLOBAL':'NUL','GIT_CONFIG_NOSYSTEM':'1','GIT_ALLOW_PROTOCOL':'file'}
    profile=base/'个人副本';profile.mkdir()
    repo=base/'offline';repo.mkdir()
    git(repo,'init','-q')
    (repo/'readme').write_text('synthetic')
    git(repo,'add','.')
    git(repo,'commit','-qm','baseline')
    legacy=old/'publishing-workbench.exe'
    app=new/'suseng.exe'
    with desktop_legacy(legacy,profile,env) as page:
        c=invoke(page,'load_workspace')['content']
        c.update(title='Old 旧稿',slug='first-day',body='Saved before migration',summary='Test migration',metadata={'date':'2024-01-01'})
        invoke(page,'save_content',content=c,assetDirectory='')
        config={'profile':'Generic Markdown','repository_path':str(repo),'auto_push':'false','auto_commit':'false'}
        invoke(page,'save_config',id='git-content',config=config,clearSecrets=[])
        job=invoke(page,'dispatch',id='git-content',action='createDraft',content=c)
        assert job['status']=='success'
        (repo/'unrelated').write_text('external')
        pending=invoke(page,'dispatch',id='git-content',action='createDraft',content=dict(c,body='revision that will meet a dirty checkout'))
        assert pending['status']!='success'
        # Unrelated dirty file forces a concrete failed job with its original snapshot.
        before=invoke(page,'publication_state',articleId=c['article_id'])
        assert len(before['mappings'])==1
        assert before['jobs']
    db=profile/'workbench.sqlite3'
    with sqlite3.connect(db) as conn:
        conn.execute("update publish_jobs set status='running' where job_id=?",[pending['job_id']])
    conn.close()
    backup=base/'backup'
    shutil.copytree(profile,backup)
    originals={}
    for name,eol in [('甲','\r\n'),('乙','\n')]:
        src=base/name/'重复.md'
        src.parent.mkdir()
        src.write_bytes(('旧文'+eol+'Draft'+eol).encode())
        originals[src]=src.read_bytes()
    for i in range(2):
        with desktop(app,profile,env) as p:
            current=invoke(p,'load_workspace')
            assert current['extensions']['git-content']['repository_path']==str(repo)
            assert current['content']==c
            after=invoke(p,'publication_state',articleId=c['article_id'])
            assert after['mappings']==before['mappings']
            jobs={j['job_id']:j for j in after['jobs']}
            assert jobs[pending['job_id']]['status']=='interrupted'
            assert jobs[job['job_id']]['receipt']==job['receipt']
            if not i:
                items=[]
                for path in originals:
                    item=invoke(p,'import_file',path=str(path),content=dict(c,article_id=''))
                    items.append(item)
                assert items[0]['article_id']!=items[1]['article_id']
                assert all(path.read_bytes()==b for path,b in originals.items())
                ext=next(iter(originals))
                ext.write_bytes(b'concurrent change\r\n')
                content=dict(items[0],body='unsaved local change')
                id=content['article_id']
                row=dict(head=dict(version=0,id=id,slug=c['slug'],title=c['title']),content=content)
                assert invoke(p,'edition',op='stage',id=id,session='fault',row=row) is None
                assert invoke(p,'edition',op='save',id=id,session='fault',row=row)['failure']=='conflict'
                assert ext.read_bytes()==b'concurrent change\r\n'
            else:
                rescue=invoke(p,'edition',op='rescue',id='',session='',row=None)
                assert rescue[0]['row']['content']['body']=='unsaved local change'
    with desktop_legacy(legacy,backup,env) as p:
        assert invoke(p,'load_workspace')['content']==c
        assert invoke(p,'publication_state',articleId=c['article_id'])['mappings']==before['mappings']
    print('Actual old config, successful Git receipt, interrupted job, Unicode, CRLF/LF, concurrent changes, recovery and rollback passed')

    engine=base/'isolated-engine'
    git(base,'clone','--no-hardlinks',env['WORKBENCH_UNIFIED_ENGINE'],str(engine))
    git(engine,'remote','remove','origin')
    shutil.copytree(Path(env['WORKBENCH_UNIFIED_ENGINE'])/'node_modules',engine/'node_modules')
    script=engine/'scripts/build-static.mjs'
    script.write_text('await new Promise(r=>setTimeout(r,60000));\n'+script.read_text(encoding='utf8'),encoding='utf8')
    git(engine,'commit','-qam','timeout injection')
    env.update(WORKBENCH_UNIFIED_ENGINE=str(engine),WORKBENCH_UNIFIED_REVISION=git(engine,'rev-parse','HEAD').decode(),WORKBENCH_BUILD_TIMEOUT_SECONDS='1')
    target=base/'offline-site'
    git(base,'clone','--no-hardlinks',str(engine),str(target))
    git(target,'remote','remove','origin')
    empty=base/'newprofile';empty.mkdir()
    with desktop(app,empty,env) as p:
        invoke(p,'save_config',id='git-content',config={'profile':'Unified Site','repository_path':str(target),'auto_push':'false','auto_commit':'false'},clearSecrets=[])
        p.get_by_test_id('new').click()
        p.get_by_label('文章标题').fill('Timeout')
        p.get_by_label('正文 Markdown').fill('Body')
        p.locator('.meta summary').click()
        p.get_by_label('Slug').fill('timeout')
        p.get_by_label('摘要').fill('Local')
        from playwright.sync_api import expect
        expect(p.locator('.paneBar [role=status]')).to_have_text('已保存')
        h=invoke(p,'edition',op='index',id='',session='',row=None)[0]
        item=invoke(p,'edition',op='get',id=h['id'],session='',row=None)
        item['content']['metadata']['date']='2024-01-01'
        command=dict(content=item['content'],version=h['version'],issued=None,confirmation=None)
        assert invoke(p,'review_edition',**command)['failure']=='garden_timeout'
        assert not (target/'content/published/posts/timeout.md').exists()
        assert not list((engine/'.build').glob('workbench-build-*'))
        (target/'content/published/posts/timeout.md').write_text('original')
        git(target,'add','.')
        git(target,'commit','-qm','existing unowned target')
        assert invoke(p,'review_edition',**command)['failure']=='conflict'
        assert (target/'content/published/posts/timeout.md').read_text()=='original'
    print('Trusted builder timeout, cleanup and existing-target refusal passed')

def desktop_legacy(binary,profile,env):
    return desktop(binary,profile,env,legacy=True)

if __name__=='__main__':run(Path(sys.argv[1]),Path(sys.argv[2]))
