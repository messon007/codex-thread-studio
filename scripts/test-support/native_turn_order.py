"""End-to-end lifecycle ordering through the installed GTK/gateway pair."""


def provider(code):
    # Reuse the private catalog and paged history. Only the live turn events
    # differ. The marker item is a barrier on the same ordered event stream.
    start = code.index("    elif method=='turn/start':")
    end = code.index("    elif method=='thread/items/list':", start)
    return code[:start] + """
    elif method=='turn/start':
        prompt=params['input'][0]['text']
        turn='old' if prompt=='interface review' else 'current'
        def notify(method, **fields):
            print(json.dumps({'method':method,'params':dict(threadId=session,**fields)}),flush=True)
        def lifecycle(status, name):
            notify('turn/'+('started' if status=='inProgress' else 'completed'),
                   turn={'id':name,'status':status})
        def marker(label):
            notify('item/completed',turnId=turn,item={'id':label,'type':'agentMessage','text':label})
        answer(identity,{'turn':{'id':turn,'status':'inProgress'}})
        lifecycle('inProgress',turn)
        if turn=='old':
            lifecycle('completed',turn)
            marker('First turn complete')
        else:
            lifecycle('completed','old')
            lifecycle('completed','unrelated-previous')
            marker('Previous completion replayed')
    elif method=='turn/steer':
        answer(identity,{'turnId':turn})
        lifecycle('inProgress','old')
        marker('Previous start replayed')
    elif method=='turn/interrupt':
        lifecycle('interrupted',turn)
        answer(identity,{})
        marker('Stop acknowledged after completion')
""" + code[end:]


def exercise(root, client, composer, runtime, shot):
    def button(name):
        return client.find(lambda n: n.get_name() == name and n.get_role_name() == 'button'
                           and client.showing(n) and client.sensitive(n))

    def barrier(text):
        client.wait(text, lambda: client.contains_text(text), seconds=10)

    def active_count():
        toggle = client.find(lambda n: n.get_name() == 'Active' and n.get_role_name() == 'toggle button'
                             and client.showing(n))
        if toggle is None:
            return None
        labels = [n.get_name() for n in client.tree() if n.get_role_name() == 'label'
                  and n.get_name().isdigit() and client.within(n, toggle)]
        return int(labels[0]) if len(labels) == 1 else None

    client.click('Send')
    barrier('First turn complete')
    client.wait('idle', lambda: button('Send') and not client.contents(composer))
    client.edit(composer, 'Second turn')
    client.click('Send')
    barrier('Previous completion replayed')
    client.wait('one active session', lambda: active_count() == 1)
    shot('replayed-completion')
    assert button('Steer') and button('Stop') and not button('Send'), 'Old completion cleared live controls'
    client.edit(composer, 'Adjust the current request')
    client.click('Steer')
    barrier('Previous start replayed')
    client.wait('steer accepted', lambda: not client.contents(composer))
    client.edit(composer, 'Keep this draft 中文😀 ')
    client.click('Stop')
    barrier('Stop acknowledged after completion')
    client.wait('idle after interrupt', lambda: button('Send') and not button('Stop'))
    client.wait('no active session', lambda: active_count() == 0)
    shot('interrupt-finished')
    assert client.text('Connected · Turn interrupted') and not client.text('Interrupt requested'), 'Late acknowledgment overwrote terminal status'
    assert client.contents(composer) == 'Keep this draft 中文😀 '
    requests = [v for v in runtime.requests(root) if v.get('method', '').startswith('turn/')]
    assert [v['method'] for v in requests] == ['turn/start', 'turn/start', 'turn/steer', 'turn/interrupt']
    assert all(v['params']['threadId'] == 'target' for v in requests)
    assert requests[2]['params']['expectedTurnId'] == 'current'
    assert requests[3]['params']['turnId'] == 'current'
    return dict(ok=True, oldCompletionIgnored=True, oldStartIgnored=True,
                activeCountMatches=True, correctSteer=True, correctStop=True, draft=True, lateStopAckIgnored=True)
