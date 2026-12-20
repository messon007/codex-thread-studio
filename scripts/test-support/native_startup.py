"""Fixed milestones emitted by the installed GTK process, in milliseconds."""
import re


def native_startup(path, *, partial=False):
    """Collect only the first occurrence of each fixed, process-local stage."""
    chains = (
        ('Start', 'Activate', 'Widgets', 'Present', 'Realized', 'Mapped', 'PresentReturned', 'Painted'),
        ('Activate', 'GatewaySpawn', 'GatewayReady', 'Preferences', 'Registry'),
        ('Preferences', 'ApplyPreferences', 'ApplyRegistry', 'Catalog', 'History'),
        ('Registry', 'ApplyRegistry'),
    )
    stages = {}
    with path.open(errors='replace') as stream:
        for line in stream:
            if line.startswith('studio-startup '):
                match = re.fullmatch(r'studio-startup ([A-Za-z]+) ([0-9]+)us', line.strip())
                assert match and match[1] not in stages, 'Invalid or repeated startup timing'
                stages[match[1]] = int(match[2])
    expected = {key for chain in chains for key in chain}
    assert set(stages) <= expected, sorted(stages)
    if not partial:
        assert set(stages) == expected, sorted(stages)
    for chain in chains:
        chain = [key for key in chain if key in stages]
        assert all(stages[a] <= stages[b] for a, b in zip(chain, chain[1:])), (chain, stages)
    return {key: value / 1000 for key, value in stages.items()}
