# Home page

홈 화면은 픽셀 글자 `Github Christmas Tree`와 내리는 눈을 배경으로 사용자명 입력창과 `🎄Let it snow!` 버튼을 보여준다. 존재하지 않는 사용자명을 제출하면 화면은 그대로 남고 입력한 값도 남는다.

## Sub-features

- `home-render`는 글자, 눈, 입력창, 버튼을 그린다.
- `home-unknown-user`는 없는 사용자명 제출 뒤 홈에 머문다.

## How to get to it (user POV)

- 앱을 `/`로 연다.
- 트리 화면에서 `Go back`을 누른다([Share and back](./share-and-back.md)에서 다룬다).

## Driving it with exact.mjs

Preconditions:

- Baseline preconditions를 충족했다.

- **홈 렌더링.** `bun exact.mjs test web`의 `home shows the username form` 테스트가 `username`, `submit`이 있고 `tree`가 없는지, 글자의 첫 픽셀(`home.rows.4.cells.2`)이 갈색인지, 눈송이 `home-flake-f0`부터 `home-flake-f364`까지 있는지 확인한다. 눈과 글자는 `verify web --shots <dir>`가 쓰는 `web-390x844-light.png`를 열어 확인한다.
- **없는 사용자 제출.** `an unknown name stays on the home screen` 테스트가 GitHub 응답을 `{"data":{"user":null}}`로 바꾸고, `username`에 `no--such--user`를 입력해 `submit`을 누른 뒤 `tree`가 없고 `draft`가 그대로인지 확인한다.
- **live.** `bun exact.mjs agent web "type username no--such--user" "tap submit" "clock data" "clock settle" tree "state draft"`를 실행한다. 트리에 `tree`가 없고 `draft`가 `no--such--user`여야 한다.

## Gotchas

- 없는 사용자에 대해 앱은 화면에 아무 메시지도 보여주지 않는다. 증명은 화면이 홈에 남는 것과 `draft`다.
- 토큰이 거부돼도 live 구동의 결과는 같다. 이 경우 없는 사용자 경로를 증명한 것이 아니다. `doctor.sh`의 토큰 줄을 먼저 본다.
- 눈송이 위치와 속도는 실행마다 다른 seed에서 나온다. 테스트에서 고정하려면 파일 맨 위에 `seed 2`를 둔다. 스크린샷 diff로 회귀를 판정하지 않는다.
- fixture는 `unknown-user`다. 되돌릴 것은 없다.
