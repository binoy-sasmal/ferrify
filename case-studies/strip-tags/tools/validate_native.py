"""Local strip-tags validation driver. Native hosts provide each role; Ferrify owns all gates."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import threading
import time
import tomllib

SCRIPT = Path(__file__).resolve()
ROOT = SCRIPT.parent if SCRIPT.parent.name == '.local-dev' else SCRIPT.parents[3] / '.local-dev'
LINUX = os.environ.get('FERRIFY_WSL_REPO', '/mnt/d/Projects/ferrify')
ENGINE = f'{LINUX}/target/release/ferrify'
STUDY = 'case-studies/strip-tags'
RUN = '.local-dev/bounded-final-run'
PROOF = '.local-dev/bounded-final-driver'
CONFIG = 'bounded-migration.toml'
SOURCE = '868072957a9502a741b1ca947a992a988f58dc2e'
HOLDOUT = '0a14f7193164981cac8f80ed779d9508f07767d0c930cac02e3422bd1b939c30'
CAPSULE = ROOT / 'v02-final-evaluator/capsule'
DEFAULT_CLAUDE = Path(os.environ.get('USERPROFILE', '')) / '.vscode/extensions/anthropic.claude-code-2.1.346-win32-x64/resources/native-binary/claude.exe'
CLAUDE = Path(os.environ.get('FERRIFY_CLAUDE_CLI', str(DEFAULT_CLAUDE)))
SERIAL = threading.Lock()
ASSIGNMENTS = {
    'analyze': 'Read case-studies/strip-tags/SCOPE.md and case-studies/strip-tags/upstream.lock. Return analysis with scope, license, and plan. The orchestrator binds the verified Git revision.',
    'prepare': 'Inspect case-studies/strip-tags/public.toml and case-studies/strip-tags/benchmarks/ferrify.toml for exact comparison modes and equivalent workload arguments. The controller confirms the locked reference and fixtures. The holdout stays private.',
    'implement': 'Inspect case-studies/strip-tags/port/Cargo.toml and the corresponding src/main.rs. This reuses your own host’s prior candidate. Check it is suitable for the already completed locked build. Do not write.',
    'verify': 'Check case-studies/strip-tags/public.toml candidate inputs and byte-exact comparator. Controller does the actual execution. Ready means authorization to verify.',
    'baseline': 'Check case-studies/strip-tags/benchmarks/ferrify.toml for byte-exact workload comparison and equivalent arguments. Controller does measurement.',
    'optimize': 'Inspect the existing baseline and primary metrics. Check whether to retain the pre-validated candidate. This is a read-only retain assessment. Report a blocker if a change is required.',
    'reverify': 'Check the unchanged candidate claim and prior public pass. Controller reruns public verification.',
    'benchmark': 'Check exact workload identity and identical output protocol. Controller does final sequential measurement.',
    'review': 'Check source and license for native execution and scoped limitations. Return a top-level review object with a findings array of detail, resolved boolean and severity (low, medium, high or critical). The orchestrator binds the validated candidate ID. Do not seek holdout data. Keep observations specific.',
}


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def dump(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_suffix(path.suffix + '.new')
    temporary.write_text(json.dumps(value, ensure_ascii=False, indent=2) + '\n', encoding='utf-8', newline='\n')
    temporary.replace(path)


def only(items, detail):
    if len(items) != 1:
        raise ValueError(f'expected one {detail}, got {len(items)}')
    return items[0]


def load_worker(arm, log, task):
    events = [json.loads(row) for row in log.read_text(encoding='utf-8-sig').splitlines() if row.strip()]
    role = 'ferrify-' + task['role']
    if arm == 'codex':
        if not events or events[-1]['type'] != 'turn.completed' or any(e['type'] == 'turn.failed' for e in events):
            raise ValueError('Codex terminal event did not complete successfully')
        items = [e['item'] for e in events if e['type'] == 'item.completed']
        spawn = only([i for i in items if i.get('tool') == 'spawn_agent'], 'native Codex spawn')
        if spawn['status'] != 'completed':
            raise ValueError('Codex native spawn did not complete')
        if not any(i.get('tool') == 'wait' and i.get('status') == 'completed' for i in items):
            raise ValueError('Codex root did not wait for its native worker')
        execution = only(spawn['receiver_thread_ids'], 'native Codex receiver')
        answer = only([i['text'] for i in items if i.get('phase') == 'final_answer'], 'Codex final result')
        trace = {'execution_id': execution, 'root_thread_id': spawn['sender_thread_id'],
                 'terminal': 'turn.completed', 'usage': events[-1].get('usage'), 'role': role}
    else:
        terminal = only([e for e in events if e['type'] == 'result'], 'Claude terminal result')
        if terminal.get('is_error') is not False or terminal.get('terminal_reason') != 'completed':
            raise ValueError('Claude terminal event did not complete successfully')
        native = only([r for e in events if isinstance(r := e.get('tool_use_result'), dict)
                       and r.get('agentId')], 'Claude native completion')
        if native.get('status') != 'completed' or native.get('agentType') != role:
            raise ValueError('Claude native completion was for the wrong role or failed')
        execution = native['agentId']
        answer = '\n'.join(c['text'] for c in native['content'] if c['type'] == 'text')
        trace = {'execution_id': execution, 'role': role, 'root_thread_id': terminal['session_id'],
                 'terminal': 'completed', 'model': native.get('resolvedModel'), 'tokens': native.get('totalTokens')}
    fenced = re.fullmatch(r'```(?:json)?\s*(\{.*\})\s*```', answer.strip(), re.DOTALL)
    worker = json.loads(fenced[1] if fenced else answer)
    if (not isinstance(worker, dict)
            or (worker.get('task_id'), worker.get('role')) != (task['task_id'], role)
            or worker.get('ready') is not True):
        raise ValueError(f'native worker did not approve its assigned claim: {worker}')
    if not isinstance(worker.get('summary'), str) or not worker['summary'].strip():
        raise ValueError('native worker summary missing')
    return worker, trace


def native_artifact(worker, phase):
    field = {'analyze': 'analysis', 'review': 'review'}.get(phase)
    if field is None:
        return worker
    direct = worker.get(field)
    extra = worker.get('extra', {})
    if not isinstance(extra, dict):
        raise ValueError('native result extra must be an object')
    nested = extra.get(field)
    if isinstance(direct, dict) and (nested is None or direct == nested):
        return direct
    if direct is None and isinstance(nested, dict):
        return nested
    keys = ('findings',) if phase == 'review' else ('scope', 'license', 'plan')
    identity = 'candidate_id' if phase == 'review' else 'source_revision'
    if direct is None and nested is None and all(key in worker for key in keys):
        return {key: worker[key] for key in (*keys, identity) if key in worker}
    raise ValueError(f'native result must supply one unambiguous {field} object')


def canonical_identity(artifact, field, expected):
    raw = artifact.get(field)
    length = len(expected)
    tokens = re.findall(rf'(?<![a-f0-9])[a-f0-9]{{{length}}}(?![a-f0-9])', raw) if isinstance(raw, str) else []
    if any(token != expected for token in tokens):
        raise ValueError(f'native artifact does not agree with the claimed {field}')
    return {**artifact, field: expected}


def launch(arm, workspace, task, log, error):
    role = 'ferrify-' + task['role']
    skill = '.agents/skills/ferrify-migration/SKILL.md' if arm == 'codex' else '.claude/skills/ferrify-migration/SKILL.md'
    native_tool = 'spawn_agent with agent_type' if arm == 'codex' else 'Agent with subagent_type'
    skill_step = f'First read {skill}. ' if task['phase'] == 'analyze' else ''
    worker_task = {
        'claim': task,
        'working_directory': str(workspace),
        'read_only_assignment': 'Paths are relative to the project root. Study files are under case-studies/strip-tags/. ' + ASSIGNMENTS[task['phase']],
        'verified_setup': 'The orchestrator locked and built the candidate, bootstrapped the oracle from the pinned revision, matched the 43-entry frozen file manifest, and checked a separate evaluator commitment. The manifest has 41 public cases and 3 workloads. The controller reruns decisive checks per stage.',
        'response_rule': f'Return JSON only with task_id exactly {task["task_id"]}, role exactly {role}, ready boolean, summary ≤80 words, and only the extra object explicitly requested. Here ready=true means your bounded read-only review found no concrete contradiction and the controller can run its own validation. Delegated tests, benchmarks, or checks outside your file allowance do not by themselves make ready false. Reserve ready=false for an actual blocker in the assigned scope.',
    }
    prompt = (skill_step + f'Use the actual native {native_tool} {role} exactly once in a fresh foreground context. '
              'No substitute. Wait until the worker returns its completed result. In Codex call the native wait '
              'tool and repeat waiting if the worker has not completed. Do not send a final response immediately '
              'after spawning. Relay the completed worker JSON exactly as your final response, with no prose. '
              'The worker stays in this Windows project and uses only bounded read-only file inspections, '
              'such as Get-Content when that is the host file-read mechanism. It must not execute either '
              'application, make edits, access other candidates or read private holdout. '
              'The root supplies deterministic WSL checks. Do not rerun them. Claim and assignment follow.\n'
              + json.dumps(worker_task, ensure_ascii=False))
    if arm == 'codex':
        trust = "projects={'" + str(workspace) + "'={trust_level='trusted'},'" + str(ROOT.parent) + "'={trust_level='trusted'}}"
        command = ['codex.exe', 'exec', '--sandbox', 'read-only', '--enable', 'multi_agent_v2',
                   '--model', 'gpt-6-luna', '-c', trust, '-c', 'model_reasoning_effort="medium"',
                   '-c', 'agents.default_subagent_model="gpt-6-luna"', '--json', '-']
    else:
        command = [str(CLAUDE), '-p', '--model', 'haiku', '--effort', 'low', '--max-turns', '5',
                   '--output-format', 'stream-json', '--verbose', '--allowedTools', 'Agent,Task,Read,Glob,Grep',
                   '--disallowedTools', 'Bash,PowerShell,Write,Edit']
    with log.open('xb') as stdout, error.open('xb') as stderr:
        result = subprocess.run(command, cwd=workspace, input=prompt.encode(), stdout=stdout, stderr=stderr,
                                timeout=420, check=False)
    if result.returncode:
        terminal = [e for line in log.read_text(encoding='utf-8-sig').splitlines()
                    if line.strip() and (e := json.loads(line)).get('type') in ('error', 'turn.failed', 'result')]
        event = terminal[-1] if terminal else {}
        detail = event.get('error', {}).get('message') or event.get('result', '')
        raise ValueError(f'{arm} host exit {result.returncode}: {detail or error}')
    return load_worker(arm, log, task)


def run_arm(arm, registered):
    workspace = ROOT / f'v02-final-{arm}'
    proof = workspace / PROOF
    proof.mkdir(exist_ok=True)

    def cli(*args):
        # A recovered Codex driver may be a separate process while an existing Claude driver is
        # still measuring. Coordinate with the same Linux flock used by the Claude controller.
        other_lock = ROOT / 'v02-final-claude' / RUN / 'state.lock'
        guard = (['/usr/bin/flock', '--exclusive', f'{LINUX}/.local-dev/v02-final-claude/{RUN}/state.lock']
                 if arm == 'codex' and other_lock.is_file() else [])
        with SERIAL:
            result = subprocess.run(['wsl.exe', '-d', 'Ubuntu', '--cd', f'{LINUX}/.local-dev/v02-final-{arm}',
                                     '-e', *guard, ENGINE, *args], capture_output=True, timeout=1800, check=False)
        value = result.stdout.decode('utf-8-sig')
        if result.returncode:
            raise ValueError(f'{arm} controller exit {result.returncode}: {result.stderr.decode()} {value[-600:]}')
        return json.loads(value)

    def op(name, *args):
        return cli('workflow', name, '--run', RUN, *args)

    try:
        if not (workspace / RUN / 'state.json').exists():
            if any(proof.iterdir()):
                raise ValueError('existing host evidence without a controller checkpoint; use a clean worktree')
            state = op('init', '--config', CONFIG)
        else:
            state = op('status')
        while state['status'] == 'running':
            if active := state.get('active'):
                task = active['task']
            else:
                task = op('claim', '--task', op('next')['task_id'])
            phase = task['phase']
            print(f'{arm} {task["task_id"]} claimed at attempt {task["attempt"]}', flush=True)
            step = proof / f'{task["task_id"]}-a{task["attempt"]}'
            step.mkdir(exist_ok=True)
            claim_path = step / 'claim.json'
            if claim_path.exists():
                if json.loads(claim_path.read_bytes()) != task:
                    raise ValueError(f'host proof is attached to a different claim: {claim_path}')
            else:
                dump(claim_path, task)
            execution = None
            artifacts = []
            if phase == 'finalize':
                summary = 'Orchestrator requests final deterministic validation of the accepted receipts.'
            else:
                trace_path = step / 'native-result.json'
                log = step / 'host.jsonl'
                if trace_path.exists():
                    prior = json.loads(trace_path.read_bytes())
                    worker, trace = load_worker(arm, log, task)
                    if prior != {'worker': worker, 'trace': trace}:
                        raise ValueError(f'native trace changed since it was captured: {log}')
                else:
                    if log.exists():
                        raise ValueError(f'interrupted host attempt; inspect {log}, then explicitly abandon if needed')
                    worker, trace = launch(arm, workspace, task, log, step / 'host.stderr')
                    dump(trace_path, {'worker': worker, 'trace': trace})
                execution, summary = trace['execution_id'], worker['summary']
                content = native_artifact(worker, phase)
                if phase == 'analyze':
                    reference = workspace / STUDY
                    lock = tomllib.loads((reference / 'upstream.lock').read_text(encoding='utf-8'))
                    upstream = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=reference / '.upstream', text=True).strip()
                    if lock['commit'] != upstream or upstream != task['source_revision']:
                        raise ValueError('the cloned reference, upstream lock and native claim must agree')
                    content = canonical_identity(content, 'source_revision', upstream)
                elif phase == 'review':
                    content = canonical_identity(content, 'candidate_id', task['candidate_id'])
                artifact = step / ({'analyze': 'analysis.json', 'review': 'review.json'}.get(phase, 'worker.json'))
                dump(artifact, content)
                artifacts.append({'path': artifact.relative_to(workspace).as_posix(), 'sha256': sha(artifact)})
                print(f'{arm} {task["task_id"]} native result saved: {execution}', flush=True)
            if phase == 'review':
                # Both executables were fixed before this driver launched. Only the current frozen
                # workspace receives a capsule, and only after its native Reviewer has returned.
                for other, expected in registered.items():
                    assert sha(ROOT / f'v02-final-{other}/target/release/strip-tags-rs') == expected
                assert task['candidate_id'] == state['frozen_candidate_id']
                destination = workspace / STUDY / '.evaluation'
                if not destination.exists():
                    shutil.copytree(CAPSULE, destination)
                assert cli('workflow', 'fingerprint', '--config', f'{STUDY}/.evaluation/holdout.toml') == HOLDOUT
            handoff = {key: task[key] for key in ('schema_version', 'run_id', 'task_id', 'attempt',
                                                  'role', 'contract_id', 'candidate_id')}
            handoff.update(status='passed', summary=summary, execution_id=execution, evidence=artifacts)
            path = step / 'handoff.json'
            dump(path, handoff)
            state = op('submit', '--result', path.relative_to(workspace).as_posix())
            print(f'{arm} {task["task_id"]} controller accepted; state={state["status"]}, phase={state["phase"]}', flush=True)
        if state['status'] != 'complete':
            raise ValueError(f'run ended {state["status"]}')
        assert sha(workspace / 'target/release/strip-tags-rs') == registered[arm]
        return True
    except (OSError, ValueError, KeyError, subprocess.TimeoutExpired) as error:
        failure = proof / f'failure-{time.time_ns()}.json'
        dump(failure, {'error': str(error), 'arm': arm})
        print(f'{arm} STOP: {error}', flush=True)
        return False


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('arms', nargs='+', choices=['codex', 'claude'])
    arguments = parser.parse_args()
    registered = {a: sha(ROOT / f'v02-final-{a}/target/release/strip-tags-rs') for a in ('codex', 'claude')}
    registration = ROOT / 'v02-final-binaries.json'
    if registration.exists():
        assert registered == json.loads(registration.read_bytes()), 'candidate bytes changed since registration'
    else:
        dump(registration, registered)
    with ThreadPoolExecutor(max_workers=2) as pool:
        outcomes = list(pool.map(lambda arm: run_arm(arm, registered), dict.fromkeys(arguments.arms)))
    return 0 if all(outcomes) else 1


if __name__ == '__main__':
    raise SystemExit(main())
