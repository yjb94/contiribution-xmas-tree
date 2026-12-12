# Share and back

트리 화면의 오른쪽 위 구석(`corner`)에 유리 공유 버튼(`symbol:share`)이 있고, 장면이 그려지면 그 왼쪽에 유리 2D/3D 토글(`mode-toggle`)이 나온다. 바 왼쪽에는 유리 Back(`back`)이 있다. 홈의 구석은 비어 있다. 홈에서 트리로 갈 때 Back과 공유는 이름이 제목으로 나는 0.48초 동안 없다. 이름이 내려앉을 때 공유가 구석에서 자라 나오고, Back으로 돌아가면 먼저 0.3초 동안 장면과 부제와 Back이 사라지고 공유와 토글이 줄어든다. 그다음 라우트가 pop하고, 홈이 다시 나타나고 폼이 한 `pitch` 올라오는 동안 이름이 제목에서 입력창으로 날아가 남는다. 흔들림은 없다. `the home has no 2D/3D button; on the tree Share grows into the corner as the name lands, the toggle beside it once the scene has drawn, and Back takes both away` 테스트가 홈에 `mode-toggle`이 없는지, 데이터가 와도 공유가 이름이 날 동안 없는지, 공유가 구석 오른쪽 끝에 서고 토글이 그 왼쪽에 7포인트 이상 떨어져 서며 제목이 토글 왼쪽에서 끝나는지, Back 뒤에 공유와 토글이 없는지 확인한다. 자라고 줄어드는 모습은 `bun exact.mjs agent web --size 390x844 "clock data" "clock +1500" "type username octo" "tap submit" "clock data" "screenshot .exact/evidence/push.png over 1200 every 80" "tap back" "screenshot .exact/evidence/back.png over 600 every 60"`의 프레임으로 본다. 공유는 브라우저에 공유 시트가 있으면(`exactPage().canShare`) 현재 트리의 주소로 공유 시트를 연다. 없으면 주소를 클립보드에 복사하고 버튼이 1초 동안 체크 표시(접근성 이름 `Copied`)로 바뀐다. Back은 홈으로 돌아간다.

## Sub-features

- `share-sheet`는 `<페이지 origin>/tree?userName=<name>`으로 플랫폼의 공유 시트를 연다.
- `share-copy`는 공유 시트가 없을 때 같은 주소를 클립보드에 쓴다.
- `share-feedback`은 복사한 뒤 버튼을 1초 동안 `symbol:checkmark`와 접근성 이름 `Copied`로 바꿨다가 `Share`로 되돌린다.
- `back-home`은 바의 유리 Back으로 홈에 돌아간다. 이름은 입력창으로 날아가 남는다. `Back fades the tree from around the name, which flies back into the input and stays there without a shake` 테스트가 `leaving`, 0.3초 뒤의 pop, `landing`, 입력창의 이름, 꺼진 `refused`를 확인한다. 프레임은 `"tap back" "screenshot .exact/evidence/back.png over 1000 every 50"`으로 본다.

## How to get to it (user POV)

- 트리 화면 바에서 공유 버튼이나 Back을 누른다.

## Driving it with exact.mjs

Preconditions:

- Baseline preconditions를 충족했다.

- **공유 시트와 복귀.** `Share hands the platform's share sheet a link with only the user name, and Back returns home` 테스트. `/tree?userName=octo&__EXPO_ROUTER_key=abc`로 열어 `tree.path`가 `/tree?userName=octo`이고 `tree.origin`이 빌드 설정 기본값(`http://127.0.0.1:8765`)이 아닌지 확인한다. `share`를 누른 뒤 `tap "@share" shared`가 공유 시트의 응답을 기다리던 요청에 답한다. 요청이 없으면 이 줄에서 실패한다. 그다음 `back`의 접근성 이름이 `Back`이고, `tap "back"` 뒤 `tree`가 없고 `username`이 있는지 확인한다.
- **복사.** `without a share sheet, Share copies the link and turns into a check for a second` 테스트. `prefer can-share false`로 공유 시트를 없애고, `share`를 누르면 접근성 이름이 `Copied`가 되고 `clock +1000` 뒤 `Share`로 돌아오는지 확인한다.
- **live.** SKILL.md Drive 절의 셋째 명령이 실제 사용자로 복사 경로와 Back을 구동한다. 트리에서 `share`의 이름이 `Copied`이고, Back 뒤 트리에 `username`이 있어야 한다.
- **홈에서 들어온 뒤의 복귀.** `another user's tree opens on its calendar again` 테스트가 홈에서 제출해 들어온 뒤 `tap back`으로 홈에 돌아가 다시 제출한다.
- **로드 실패에서의 복귀.** `a tree that fails to load says so in the scene's place and goes back from there` 테스트가 `tree-error-back`으로 홈에 돌아간다.

## Gotchas

- 공유 시트에 넘긴 주소와 클립보드에 쓴 내용은 Exact의 테스트와 agent로 읽을 수 없다. agent의 공유 시트는 응답을 기다리는 요청일 뿐이고 `logs`에 `share: shared`만 남긴다. 테스트는 넘기는 값(`tree.origin`, `tree.path`)과 버튼 상태로 증명한다.
- Back은 앱이 그리는 유리 버튼(`back`)이고 `main`의 `navigationBack`이 가리킨다. 그래서 웹 호스트는 자기 Back을 그리지 않고, `back` 동작도 이 버튼을 누른다. iOS에서는 같은 버튼이 시스템 Back이 된다.
- 링크의 앞부분은 웹에서 페이지의 실제 origin이다(`modules/web/index.js`). 테스트 서버의 포트는 실행마다 달라서 테스트는 링크 전체를 고정값과 비교하지 못하고 origin과 path를 따로 확인한다.
- 네이티브 호스트에는 페이지 모듈이 없어서 빌드 설정 `SITE_URL`을 쓴다. 이 경로는 빌드해 본 적이 없다.
- fixture는 `fake-quiet-year`다. 되돌릴 것은 없다.
