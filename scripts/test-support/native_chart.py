"""Exercise the shared chart surface through public controls on an owned display."""
import subprocess
import time


def prepare(root):
    rows = [('Startup', 52), ('Regulation', 41), ('Load step', 23),
            ('Overcurrent', 18), ('Recovery', 12), ('Shutdown', 8)]
    (root/'project/review.md').write_text(
        '# Validation report\n\n## Completed checks\n\n'
        'Review the number of passing cases in each group.\n\n'
        '| Group | Passed | Failed |\n| --- | ---: | ---: |\n' +
        ''.join(f'| {name} | {n} | {n % 7} |\n' for name, n in rows) +
        '\n## Next steps\n\nReview unresolved failures before release.\n')
    (root/'project/changes.csv').write_text(
        'Group,Change\n' + ''.join(f'{name},{n-20}\n' for name, n in rows))


def exercise(root, bundle, client, composer, shot, chinese, keys, controls):
    files = [root/'project/review.md', root/'project/changes.csv']
    original = [path.read_bytes() for path in files]
    chart, grid = ('图表', '网格') if chinese else ('Chart', 'Grid')

    def shown(name):
        return client.find(lambda n: client.showing(n) and n.get_name() == name)

    def capture(name):
        time.sleep(.5)
        shot('chart-' + name)

    client.wait('first data row', lambda: shown('Startup'))
    def geometry(name, role):
        node=client.wait(name, lambda:client.find(lambda n:client.showing(n)
            and role in n.get_role_name() and n.get_name()==name))
        box=node.get_component_iface().get_extents(client.api.CoordType.WINDOW)
        return (box.x, box.y, box.width, box.height)

    columns = '列' if chinese else 'Columns'
    apply = '应用' if chinese else 'Apply'
    locate = '查找列' if chinese else 'Find column'
    counter = lambda n: f'已选择 {n}/3 列' if chinese else f'{n} of 3 selected'
    def picker(n):
        client.click(f'{columns} {n}/3')
        return client.wait('column search', lambda: client.find(lambda n:
            n.get_name()==locate and client.showing(n) and n.get_editable_text_iface()))
    def checkbox(name):
        return client.find(lambda n:n.get_role_name()=='check box' and n.get_name()==name and client.showing(n))
    search=picker(3)
    client.wait('all selected',lambda: shown(counter(3)))
    time.sleep(.6)
    shot('column-picker-all')
    client.click('清空' if chinese else 'Clear')
    client.wait('empty draft',lambda: shown(counter(0)) and not client.sensitive(shown(apply)))
    client.edit(search,'group ')
    client.wait('literal trailing space',lambda:shown('没有匹配的列' if chinese else 'No matching columns'))
    client.edit(search,'gRoUp')
    client.wait('one filtered checkbox',lambda:checkbox('Group') and not checkbox('Failed'))
    client.toggle('Group',keys)
    client.edit(search,'passed')
    client.toggle('Passed',keys)
    client.wait('staged subset',lambda:shown(counter(2)) and shown(f'{columns} 3/3'))
    time.sleep(.6)
    shot('column-picker-filter')
    keys([0xff1b])
    client.wait('dismiss keeps original', lambda: not shown(apply) and shown('Failed'))
    # Space can only reopen the menu when Escape restored keyboard focus.
    keys([0x20])
    client.wait('reopen draft from keyboard',lambda: shown(counter(2)) and shown(apply))
    client.click(apply)
    client.wait('first subset',lambda: shown('Passed') and not shown('Failed') and shown('52'))
    search=picker(2)
    client.edit(search,'Passed')
    client.toggle('Passed',keys)
    client.edit(search,'Failed')
    client.toggle('Failed',keys)
    client.click(apply)
    client.wait('equal size subset keeps first header but replaces second',
                lambda: shown('Group') and shown('Failed') and not shown('Passed') and shown('3') and not shown('52'))
    search=picker(2)
    client.edit(search,'Failed')
    client.click('全选' if chinese else 'Select all')
    client.wait('select all spans filter',lambda:shown(counter(3)))
    client.click('重置列宽' if chinese else 'Reset column widths')
    client.click(apply)
    client.wait('all restored',lambda: shown('Passed') and shown('Failed') and shown('52'))
    capture('table')
    before=geometry(chart, 'button')
    client.click(chart)
    title = 'Passed · 当前页' if chinese else 'Passed · Current page'
    client.wait('visible page chart', lambda: shown(title) and shown('52') and shown('8'))
    capture('markdown')
    after=geometry(grid, 'button')
    assert all(abs(a-b)<=1 for a,b in zip(before,after)),(before,after)
    settings, apply, copy = (('图表设置', '更新图表', '复制图表数据') if chinese else
                             ('Chart settings', 'Update chart', 'Copy chart data'))
    # Let the previous screenshot notification leave the private display.
    time.sleep(6)
    client.click(settings)
    client.wait('settings popup', lambda: shown(apply))
    capture('settings')
    def last_choice():
        for key in (0x20, 0xff57, 0xff0d):
            keys([key])
            time.sleep(.3)
    last_choice()
    for _ in range(8):
        current = client.find(lambda n: n.get_state_set().contains(client.api.StateType.FOCUSED))
        if current and current.get_name() == '2 · Passed':
            break
        keys([0xff09])
    else:
        raise RuntimeError('Value field is not keyboard reachable')
    last_choice()
    capture('settings-selected')
    assert shown('3 · Failed') and shown('1 · Group')
    client.click(apply)
    updated = 'Failed · 当前页' if chinese else 'Failed · Current page'
    client.wait('selected field', lambda: shown(updated) and not shown(title))
    client.click(copy)
    time.sleep(.3)
    assert controls.clipboard_text() == ('Group\tFailed\nStartup\t3\nRegulation\t6\n'
                                         'Load step\t2\nOvercurrent\t4\nRecovery\t5\nShutdown\t1')
    capture('columns')
    client.click(grid)
    client.wait('original table after chart', lambda: shown('Startup') and not shown(updated))
    subprocess.run([str(bundle/'codex-thread-studio-gnome'), str(files[1])],
                   check=True, timeout=15, capture_output=True)
    close, more = ('关闭表格', '更多操作') if chinese else ('Close table', 'More actions')
    client.wait('CSV loaded', lambda: shown(close) and shown('Change'))
    client.workspace_action(chart, close, more)
    title = 'Change · 6 个值' if chinese else 'Change · 6 values'
    client.wait('signed CSV chart', lambda: shown(title) and shown('32') and shown('-12'))
    capture('csv')
    client.workspace_action(grid, close, more)
    client.wait('CSV restored', lambda: shown('Change') and not shown(title))
    assert [path.read_bytes() for path in files] == original
    assert client.contents(composer) == 'interface review'
