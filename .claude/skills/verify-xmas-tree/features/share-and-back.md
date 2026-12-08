# Share and back

트리 화면 통계 아래에 `Share Link` 버튼과 `Go back` 버튼이 있다. `Share Link`는 현재 트리의 주소를 클립보드에 복사하고 1초 동안 `Successfully Copied!`로 바뀐다. `Go back`은 홈으로 돌아간다.

## Sub-features

- `share-copy`는 `<페이지 origin>/tree?userName=<name>`을 클립보드에 쓴다.
- `share-feedback`은 버튼 문구를 `Successfully Copied!`로 바꿨다가 1초 뒤 `Share Link`로 되돌린다.
- `back-home`은 `Go back`으로 홈에 돌아간다.

## How to get to it (user POV)

- 트리 화면에서 통계가 다 나타난 뒤 `Share Link` 또는 `Go back`을 누른다.

## Driving it with exact.mjs

Preconditions:

- Baseline preconditions를 충족했다.

- **공유와 복귀.** `Share Link shares only the user name, confirms for a second, and Go back returns home` 테스트. `/tree?userName=octo&__EXPO_ROUTER_key=abc`로 열어 `tree.path`가 `/tree?userName=octo`이고 `tree.origin`이 빌드 설정 기본값(`http://127.0.0.1:8765`)이 아닌지 확인하고, `share`를 눌러 `share-label`이 `Successfully Copied!`가 되는지, `clock +1000` 뒤 `Share Link`로 돌아오는지, `back`을 누른 뒤 `tree`가 없고 `username`이 있는지 확인한다.

- **실제 클립보드.** `.claude/skills/verify-xmas-tree/scripts/share-live.sh`를 실행한다. `/tree?userName=torvalds&junk=1`을 진짜 Chrome으로 열고 `Share Link`를 클릭한 뒤 `navigator.clipboard.readText()`가 정확히 `http://127.0.0.1:8799/tree?userName=torvalds`인지 확인한다. 마지막 줄 앞에 `PASS clipboard holds the clean tree URL`이 나와야 한다.

## Gotchas

- 클립보드에 실제로 쓰인 내용은 Exact의 테스트와 agent로 읽을 수 없다. agent 아래에서 `copyText`는 세션의 메모리 클립보드에 쓴다. 그래서 `share-copy`의 증명은 `share-live.sh`다.
- 링크의 앞부분은 웹에서 페이지의 실제 origin이다(`modules/web/index.js`). 테스트 서버의 포트는 실행마다 달라서 테스트는 링크 전체를 고정값과 비교하지 못한다. 테스트는 origin과 path를 따로 확인한다.
- 네이티브 호스트에는 페이지 모듈이 없어서 빌드 설정 `SITE_URL`을 쓴다. 이 경로는 빌드해 본 적이 없다.
- 이 테스트는 딥링크로 들어간 뒤 `Go back`을 누른다. 홈에서 제출해 들어온 뒤의 `Go back`은 어떤 테스트도 다루지 않는다.
- fixture는 `fake-week`다. 되돌릴 것은 없다.
