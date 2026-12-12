---
name: verify-xmas-tree
description: ContributionXmasTree(Expo Exact 앱)의 웹 호스트를 Exact의 verify, test, agent로 구동해 증거를 남긴다. 홈 화면, 사용자명 제출, 트리 화면, 트리 모양과 명암, 등장 연출, 3D 트리 장면과 땅, 오너먼트와 별, 3D 눈, 탭한 자리에 내리는 눈, 바의 제목과 총합, 유리 컨트롤, 트리의 2D/3D 토글, 홈을 끌어서 바꾸는 시점, 누른 채 끄는 눈, 공유, 로드 실패를 바꾼 뒤 동작을 증명해야 할 때 쓴다. iOS와 Android 호스트는 아직 다루지 않는다.
---

# verify-xmas-tree

GitHub 사용자명을 받아 1년치 contribution을 3D 픽셀 트리로 그리는 Exact 앱을 검증한다. 검증 방식은 Exact가 정한 것을 따른다. 동작은 `app.test.contract`의 테스트가 가짜 GitHub 응답으로 단언하고, `verify`가 그 테스트를 돌린 뒤 테스트가 끝난 화면을 찍는다. agent는 테스트 밖에서 손으로 구동해 이유를 볼 때 쓴다. 근거는 `.exact/checkout/docs/start-here.md`의 verify 표와 `bun exact.mjs agent web --help all`이다.

모든 명령은 레포 루트에서 실행한다. 먼저 다음을 실행한다.

```sh
export PATH="$HOME/.bun-1.4.2/bin:$HOME/.cargo/bin:$PATH"
```

`verify`, `test`, `agent`는 각자 앱을 빌드하고 자기 복사본을 임시 포트로 서빙한 뒤 스스로 종료한다. 따로 띄워 둘 서버가 없다. GPU 모듈이 있는 앱이라 Exact가 WebGPU가 되는 Chrome for Testing을 직접 고른다. 그래서 테스트와 agent의 스크린샷에 3D 캔버스가 찍힌다.

## Launch

```sh
bun exact.mjs verify web --shots .exact/evidence/$(date -u +%Y%m%dT%H%M%SZ)
bun test
```

`verify`는 포그라운드로 실행하고 타임아웃은 600초로 둔다. 2026-12-08 실측은 첫 빌드 포함 약 5분이었다. 마지막 줄이 `verify: clean …; rust (contiribution-xmas-tree-gpu): clean`이면 통과다. `verify: N problems`면 종료 코드가 0이어도 실패로 다룬다. `rust fmt … unformatted`가 나오면 줄에 적힌 fix 명령을 실행하고 다시 돌린다. 보고서 전체를 읽는다.

`verify` 한 번이 하는 일은 다음과 같다.

- 빌드한다.
- `app.test.contract`의 테스트 30개를 돌린다.
- 첫 화면과 테스트마다 끝 화면을 390x844와 1280x900, 라이트와 다크로 `check`한다.
- 접근성 트리를 읽고, 최대 글자 크기에서 넘치는 것이 없는지 본다.
- `gpu/` crate에 `cargo test`, clippy, fmt를 돌린다(debug 빌드).

`bun test`는 `tree.test.ts`(트리 알고리즘 `tree.ts`의 성질, 38개, 1초 안)다. `verify`가 돌리지 않으므로 따로 실행한다.

사람이 직접 보려면 `bun exact.mjs web`으로 dev 서버(`http://127.0.0.1:8765/`)를 띄운다. 포그라운드에 머무르므로 검증 실행에서는 쓰지 않는다.

## Doctor

```sh
.claude/skills/verify-xmas-tree/scripts/doctor.sh
```

읽기 전용이고 몇 초 안에 끝난다. 뭔가 이상하면 이것부터 돌린다.

- Bun이 1.4.2 이상이고 rustup이 있는지 본다.
- `.exact/checkout`이 Exact 체크아웃을 가리키는지 보고, 그 경로와 커밋을 출력한다.
- Exact의 `setup --check --platform web`으로 웹 툴체인이 그 체크아웃과 맞는지 본다. 다르면 실행할 `setup` 명령을 출력한다.
- `GITHUB_TOKEN`을 GitHub가 받아 주는지 본다. 이 줄만 `FAIL`이면 `verify`와 `test`는 그대로 통과한다. 실제 GitHub를 부르는 agent 구동만 못 한다.

## Drive

테스트 밖에서 화면을 직접 구동할 때는 agent를 쓴다. 한 명령에 여러 동작을 순서대로 넣는다. 포그라운드로 실행하고 타임아웃은 120초로 둔다(실측 6초 안팎).

```sh
bun exact.mjs agent web --url "/tree?userName=torvalds" "clock data" "state drawn.stage" "screenshot .exact/evidence/intro.png over 7000 every 250" "clock +40000" "state drawn.snow" "state tree.total" "screenshot .exact/evidence/tree.png"
bun exact.mjs agent web --url "/tree?userName=octo" --fail-fetch https://api.github.com "clock data" tree
bun exact.mjs agent web --url "/tree?userName=torvalds" "clock data" "prefer can-share false" "tap share" tree "tap back" "clock settle" tree
```

- 시간은 `clock` 동작으로만 흐른다. `clock data`는 응답을 도착시키고, `clock +<ms>`는 시계를 진행시킨다. `clock until state <path> == <JSON> within <ms>`는 시계를 멈춘 채 실시간으로 기다리므로 장면의 연출이나 눈을 기다리는 데 쓰지 않는다. 빈 날이 많은 해라 `state drawn.snow`가 아직 `falling`이면 `clock +<ms>`를 더 넣는다. `sleep`으로 기다리지 않는다.
- `screenshot <png> over <ms> every <ms>`는 그동안의 프레임을 `<png>.frames/`에 한 장씩 쓰고, `<png>`에는 프레임을 모은 한 장을 쓴다. 등장 연출과 눈이 내리는 모습은 이것으로 본다.
- 캔버스의 한 점을 누르려면 `"tap scene down at <x> <y>" "tap up"`을 쓴다. 좌표는 캔버스 안의 점이다. 누르는 순간 눈송이 6개가 풀리므로 `tap up` 전에 `"clock +100" "state drawn.dropped"`로 세어도 6이다. 누른 채 끄는 눈은 `"tap scene drag 220 0 from 80 330 press 600 over 1500 hold 100"`이다(누른 동안 시계가 간다). 2026-12-12에 이것으로 `dropped`가 6에서 34가 되고 `view`는 `3d` 그대로였다.
- Reduce Motion은 `prefer prefers-reduced-motion reduce`, Reduce Transparency(불투명한 유리)는 `prefer prefers-reduced-transparency reduce`, 화면 크기는 `--size <w>x<h>`다. 웹의 스크린샷은 1포인트에 1픽셀이고 `--scale`은 웹에서 거부된다(iOS, macOS 전용).
- 트리의 시점은 구석의 유리 토글 `mode-toggle`로 바꾼다. 장면이 그려진 뒤(`drawn.presented`)에만 있고, 글자는 바꿀 시점(`2D`, `3D`), 접근성 이름은 `Show 2D`/`Show 3D`다. `bun exact.mjs agent web --url "/tree?userName=torvalds" "clock data" "clock +12000" "tap mode-toggle" "clock +1500" "state drawn.view"`는 `"flat"`을 낸다. 카메라는 0.8초 동안 돌므로 `"tap mode-toggle" "clock +400" "state drawn.view"`는 `"turning"`이다. 3D로 돌아갈 때는 0.3초를 기다린 뒤 돌므로 다시 누르고 0.2초 뒤에는 아직 `"flat"`이고 1.2초 뒤에 `"3d"`다(2026-12-12 확인). 도는 모습은 `"tap mode-toggle" "screenshot … over 1200 every 100"`으로 본다.
- 홈의 시점은 버튼 없이 홈을 위아래로 끌어 바꾼다. 끄는 거리는 캔버스 높이의 0.4가 한 바퀴다(기본 창 420x900에서 360포인트). 반쯤 잡고 있는 모습은 `"tap home down at 195 200" "tap move by 0 180 over 200" "tap hold 500" "state homeDrawn.view" "screenshot …"`(`turning`)으로, 손을 뗀 뒤는 `"tap up" "screenshot … over 1400 every 200"`으로 본다. 반을 넘겨 천천히 떼면 `flat`, 못 미치면 `3d`로 돌아간다. 짧게 튕기면 가까운 끝이 아니라 튕긴 쪽으로 간다. 홈의 입력창에서 시작한 끌기는 입력창이 가져가 시점을 바꾸지 않는다.
- GitHub 조회 실패는 `--fail-fetch https://api.github.com`로 만든다. 토큰이 없어도 된다.
- 뒤로는 바의 유리 버튼 `back`이다. `tap back`으로 누른다. 누르면 트리가 0.3초 동안 이름 둘레에서 사라진 뒤 pop하므로(`leaving`), `main`의 `navigationBack`이 가리키는 같은 버튼을 누르는 `back` 동작은 pop이 바로 오지 않았다며 `back refused`를 남긴다. 동작은 그대로 일어나지만 테스트와 구동에서는 `tap back`을 쓴다. `back` 동작은 키보드처럼 누르는 것이라 홈 라우트에 0.2초 포커스 링이 보이고, 포인터로 누르면 보이지 않는다.
- agent는 공유 시트가 있는 브라우저(`can-share` 참)로 뜬다. `tap share` 뒤 공유 시트가 응답을 기다리므로 `tap @share shared`나 `tap @share dismissed`로 답한다. 복사 경로는 `prefer can-share false`로 본다.
- `--fail-fetch`가 아닌 구동은 실제 GitHub를 부르므로 `doctor.sh`의 토큰 줄이 `ok`여야 한다. agent에는 응답을 가짜로 넣는 동작이 없다. 가짜 응답이 필요하면 `app.test.contract`에 테스트를 쓰고 `verify --shots`로 끝 화면을 찍는다.

핸들은 `testId`다.

| 대상 | testId |
| --- | --- |
| 홈 화면 루트(위아래로 끌면 3D 장면의 시점이 바뀐다) | `home` |
| 홈 제목(접근성 이름 `Github Christmas Tree`. 3D 장면이 그려지면 투명해진다) | `lettering` |
| 홈 3D 캔버스(글자 나무와 끝없는 눈. 탭은 받지 않는다) | `home-scene` |
| 홈 로더(3D가 0.3초 안에 그려지지 않을 때만, 접근성 이름 `Loading`) | `loader` |
| 사용자명 유리 입력(placeholder와 접근성 이름 `GitHub username`) | `username` |
| 물든 유리 제출 버튼(`Let it snow`) | `submit` |
| 오른쪽 위 구석(두 라우트 위에 하나. 트리에서만 2D/3D 토글과 공유가 있고 홈에서는 비어 있다) | `corner` |
| 트리 화면 루트 | `tree` |
| 바의 유리 뒤로(접근성 이름 `Back`) | `back` |
| 바의 제목(`@<name>`) | `title` |
| 바의 부제(contribution 총합, `2,929 contributions`). 장면이 있으면 잔디 표가 들릴 때 생긴다 | `total` |
| 잔디 표 위의 캡션(`Loading contributions`, 그다음 `<총합> contributions in the last year`). 표가 정면으로 누워 있는 동안만 있다 | `caption` |
| 캡션의 숫자(부제로 날아가는 shared element `total`) | `caption-count` |
| 캡션의 글을 화면 읽기 프로그램에 알리는 보이지 않는 `role="status"` | `caption-status` |
| 구석의 유리 2D/3D 토글(트리에서 장면이 그려진 뒤, 공유 왼쪽. 글자 `2D`/`3D`, 접근성 이름 `Show 2D`/`Show 3D`) | `mode-toggle` |
| 구석의 유리 공유 버튼(트리에서만, 접근성 이름 `Share`, 복사한 뒤 1초 동안 `Copied`) | `share` |
| 트리 격자(상자 격자와 DOM 눈을 담는다. 3D 트리도 이 자리에 그려진다) | `grid` |
| 상자 격자(WebGPU가 없거나, 있어도 장면이 5초 안에 첫 프레임을 내지 못했을 때만 마운트되는 2D 트리) | `boxes` |
| WebGPU가 없을 때 날마다의 상자를 담는 층(격자 가운데) | `days` |
| WebGPU가 없을 때 한 날의 상자 | `day-w<주>d<요일>` |
| 3D 트리 캔버스(트리 화면을 바 밑까지 꽉 채운다. 트리가 선 뒤 누르면 그 자리에 눈이 내리고, 누른 채 끌면 눈이 따라간다. 2D도 이 캔버스의 평면 시점이다) | `scene` |
| 로드 실패의 유리 `Go back` 버튼(`Couldn't load this tree` 아래) | `tree-error-back` |
| DOM 눈송이(홈, 그리고 트리의 2D. 3D에서는 투명한 채 마운트돼 있다) | `home-flake-f<n>`, `tree-flake-f<n>` |

홈 장면이 알리는 값은 `state homeDrawn`으로 읽는다. `presented`, `view`(`3d`, `turning`, `flat`), `letters`(글자 나무 수, 19), `snow`(`falling`, Reduce Motion이면 `still`)다. 앱의 `risen`(일어나기 시작함), `home.gpu`(WebGPU 어댑터가 있음)도 `state`로 읽는다. 여는 순서는 `"clock data" "screenshot … over 1600 every 200"`으로 보고, 홈의 3D는 `"clock data" "clock +2000" "screenshot …"`으로 보고, 눕는 모습은 `"tap home drag 0 250 from 195 200 press 20 over 200 hold 100" "screenshot … over 1400 every 200"`으로 본다.

상태는 `state draft`, `state userName`, `state tree.total`처럼 읽는다. 장면이 알리는 값은 `state drawn`으로 읽는다. 값은 다음과 같다.

- `presented`: 캔버스가 첫 프레임을 냈는지.
- `stage`: `calendar`, `highlight`, `gathering`, `tree`.
- `sky`: 장면이 하늘을 깐 `underBar`의 천분율. 앱의 `underBarMilli`와 같아야 한다.
- `left`, `top`: 잔디 표 첫 칸의 왼쪽 위(캔버스 너비와 높이의 만분율). 캡션이 여기에 선다.
- `blocks`, `ornaments`.
- `lights`: 트리를 감은 전구 수. green day가 없으면 0이다.
- `days`: 잔디 표의 칸 수. 답을 기다리는 동안은 366이다.
- `flakes`: 1년치 눈송이 수.
- `split`: 눈송이 하나가 풀리는 알갱이 수.
- `dropped`: 누름과 Enter로 더한 눈송이 수.
- `grains`: 쌓인 알갱이 수(굳은 칸 포함). `perched`는 그중 트리 위에 얹힌 수다.
- `snow`: `waiting`, `falling`, `settled`.
- `view`: `3d`, `turning`(토글을 누른 뒤 도는 중), `flat`.

## Evidence

- 증거는 `.exact/evidence/<UTC 시각>/`에 둔다(`.exact/`는 gitignore돼 있다). `verify --shots`는 첫 화면 4장, 테스트마다 끝 화면 `web-t<n>-<테스트 이름>.png`, `web-relaunch.png`를 쓴다.
- `.exact/verify/web-findings.txt`와 `.exact/verify/properties.txt`는 마지막 `verify`의 finding과 영수증이다. 다음 실행이 덮어쓰므로 남길 것은 증거 디렉터리로 복사한다.
- `verify: clean`만 보고 끝내지 않는다. 바꾼 기능에 해당하는 끝 화면 스크린샷을 직접 읽는다. 3D 장면의 그림은 이 스크린샷과 agent 프레임으로만 확인한다. 테스트는 장면이 알리는 값만 단언한다.
- 테스트 통과와 live 구동을 구분해서 보고한다. live 구동에서는 화면 숫자를 같은 실행의 `state tree` 값과 비교한다.

## Fixtures

만들거나 지우는 데이터는 없다. fixture는 `features/fixtures/README.md`에 적힌 GitHub 사용자명과 `app.test.contract` 안의 가짜 응답이다. 되돌릴 것이 없다.

## Cleanup

`verify`, `test`, `agent`는 끝나면 자기 서버와 브라우저를 스스로 정리한다. 중단된 실행이 남긴 빌드 산출물은 `target/web-runs/` 아래에 있고 지워도 된다. `.exact/evidence/`는 지우지 않는다. 프로세스를 이름으로 죽이지 않는다.

## Helpers

| 스크립트 | 호출 | 역할 |
| --- | --- | --- |
| `scripts/doctor.sh` | `.claude/skills/verify-xmas-tree/scripts/doctor.sh` | 툴체인, Exact 체크아웃, GitHub 토큰을 읽기 전용으로 검사한다 |
