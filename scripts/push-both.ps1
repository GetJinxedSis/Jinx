param(
    [string]$Branch = "main",
    [string]$GtahubRemote = "gtahub",
    [string]$GithubRemote = "origin",
    [string]$GtahubEmail = "getjinxedsis@noreply.git.gtahub.st",
    [string]$GithubEmail = "369599958+GetJinxedSis@users.noreply.github.com",
    [switch]$ForceGitHub
)

$ErrorActionPreference = "Stop"

$repoRoot = (git rev-parse --show-toplevel).Trim()
if (-not $repoRoot) {
    throw "Not inside a git repository."
}
Push-Location $repoRoot
try {
    $tip = (git rev-parse --verify "refs/heads/$Branch").Trim()
    Write-Host "=== 1. Pushing $Branch ($($tip.Substring(0, 7))) -> $GtahubRemote/$Branch ($GtahubEmail) ===" -ForegroundColor Cyan
    git push $GtahubRemote "refs/heads/${Branch}:refs/heads/${Branch}"
    if ($LASTEXITCODE -ne 0) {
        throw "Push to $GtahubRemote failed with exit code $LASTEXITCODE"
    }

    Write-Host "=== 2. Building deterministic GitHub mirror ref ($GithubEmail) ===" -ForegroundColor Cyan
    $py = @'
import subprocess, sys

branch, src_email, dst_email = sys.argv[1], sys.argv[2].encode(), sys.argv[3].encode()
revs = subprocess.check_output(["git", "rev-list", "--reverse", f"refs/heads/{branch}"]).decode().splitlines()
if not revs:
    raise SystemExit("No commits found")

old_tag = b"<" + src_email + b">"
new_tag = b"<" + dst_email + b">"
mapping = {}

for sha in revs:
    raw = subprocess.check_output(["git", "cat-file", "commit", sha])
    header_bytes, sep, body = raw.partition(b"\n\n")
    out_lines = []
    for line in header_bytes.split(b"\n"):
        if line.startswith(b"parent "):
            p = line[7:].decode()
            out_lines.append(b"parent " + mapping[p].encode())
        elif line.startswith((b"author ", b"committer ")):
            out_lines.append(line.replace(old_tag, new_tag))
        else:
            out_lines.append(line)
    new_raw = b"\n".join(out_lines) + sep + body
    new_sha = subprocess.check_output(
        ["git", "hash-object", "-t", "commit", "-w", "--stdin"],
        input=new_raw,
    ).decode().strip()
    mapping[sha] = new_sha

tip = mapping[revs[-1]]
subprocess.check_call(["git", "update-ref", f"refs/github/{branch}", tip])
print(f"{tip} {len(revs)}")
'@
    $pyResult = ($py | python - $Branch $GtahubEmail $GithubEmail).Trim()
    if ($LASTEXITCODE -ne 0) {
        throw "Failed to build GitHub mirror ref"
    }
    $parts = $pyResult -split '\s+'
    $ghTip = $parts[0]
    $count = $parts[1]
    Write-Host "Mapped $count commits -> refs/github/$Branch ($($ghTip.Substring(0, 7)))" -ForegroundColor Green

    Write-Host "=== 3. Pushing refs/github/$Branch -> $GithubRemote/$Branch ===" -ForegroundColor Cyan
    $env:JINX_ALLOW_GITHUB_PUSH = "1"
    try {
        if ($ForceGitHub) {
            git push --force-with-lease $GithubRemote "refs/github/${Branch}:refs/heads/${Branch}"
        } else {
            git push $GithubRemote "refs/github/${Branch}:refs/heads/${Branch}"
        }
        if ($LASTEXITCODE -ne 0) {
            throw "Push to $GithubRemote failed with exit code $LASTEXITCODE"
        }
    } finally {
        Remove-Item Env:JINX_ALLOW_GITHUB_PUSH -ErrorAction SilentlyContinue
    }
    Write-Host "=== Done: $GtahubRemote/$Branch ($($tip.Substring(0, 7))) & $GithubRemote/$Branch ($($ghTip.Substring(0, 7))) ===" -ForegroundColor Green
} finally {
    Pop-Location
}
