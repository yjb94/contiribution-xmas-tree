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

- **공유와 복귀.** `Share Link confirms for a second, and Go back returns home` 테스트. `tree.link`가 비어 있지 않고 빌드 설정 기본값(`http://127.0.0.1:8765/...`)이 아닌지 확인하고, `share`를 눌러 `share-label`이 `Successfully Copied!`가 되는지, `clock +1000` 뒤 `Share Link`로 돌아오는지, `back`을 누른 뒤 `tree`가 없고 `username`이 있는지 확인한다.

## Gotchas

- 클립보드에 실제로 쓰인 내용은 테스트로 읽을 수 없다. agent 아래에서 `copyText`는 사람의 클립보드가 아니라 세션의 메모리 클립보드에 쓴다. 실제 브라우저에서 붙여넣어 확인한 적은 없다.
- 링크의 앞부분은 웹에서 페이지의 실제 origin이다(`modules/web/index.js`). 테스트 서버의 포트는 실행마다 달라서 테스트는 링크 전체를 고정값과 비교하지 못한다. 정확한 값은 일부러 틀린 기대값을 넣은 임시 테스트(`expect state tree.link == "x"`)의 실패 메시지로 읽는다.
- 네이티브 호스트에는 페이지 모듈이 없어서 빌드 설정 `SITE_URL`을 쓴다. 이 경로는 빌드해 본 적이 없다.
- 이 테스트는 딥링크로 들어간 뒤 `Go back`을 누른다. 홈에서 제출해 들어온 뒤의 `Go back`은 어떤 테스트도 다루지 않는다.
- fixture는 `fake-week`다. 되돌릴 것은 없다.
