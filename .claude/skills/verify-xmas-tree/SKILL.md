---
name: verify-xmas-tree
description: ContributionXmasTree(Expo Exact 앱)의 웹 호스트를 Exact의 verify와 agent, 진짜 Chrome으로 구동해 증거를 남긴다. 홈 화면, 사용자명 제출, 트리 화면, 트리 모양과 명암, 등장 연출(잔디 표가 하늘이 되고 트리가 모인다), 3D 트리 장면, 오너먼트와 별, 3D 눈(결정, 쌓임, 충돌), 탭한 자리에 내리는 눈, 통계, 공유 링크를 바꾼 뒤 동작을 증명해야 할 때 쓴다. iOS와 Android 호스트는 아직 다루지 않는다.
---

# verify-xmas-tree

GitHub 사용자명을 받아 1년치 contribution을 픽셀 트리로 그리는 Exact 앱을 검증한다. 트리 화면의 GPU 캔버스는 먼저 1년치 잔디 표를 보여 주고, 가장 바쁜 날들이 오너먼트로 튀어 오른 뒤, 잔디 표가 통째로 화면 위로 올라가 하늘이 되는 동안 초록 날들이 자기 칸으로 떨어져 3D 블록 트리가 된다. 하늘에 남은 빈 날은 하나씩 작은 큐브로 된 눈 결정으로 풀려 내리고, 트리와 땅에 닿은 자리에서 알갱이로 흩어져 쌓인다. 트리가 선 뒤 캔버스를 탭하면 그 자리에서 눈송이 여섯 개가 내린다. 모든 명령은 레포 루트에서 실행한다. Exact가 요구하는 Bun 1.4.2와 rustup이 PATH에 있어야 하므로 먼저 다음을 실행한다.

```sh
export PATH="$HOME/.bun-1.4.2/bin:$HOME/.cargo/bin:$PATH"
```

Exact의 `verify`, `test`, `agent`는 각자 앱을 빌드하고 자기 복사본을 임시 포트로 서빙한 뒤 스스로 종료한다. 따로 띄워 둘 서버가 없고, 여러 실행이 포트를 두고 다투지 않는다.

## Launch

```sh
bun exact.mjs verify web --shots .exact/evidence/$(date -u +%Y%m%dT%H%M%SZ)
```

포그라운드로 실행하고 타임아웃은 180초로 둔다(실측 62초에서 96초, Contract 컴파일러를 처음 빌드하는 실행은 약 4분). 마지막 줄이 `verify: clean`이면 통과다. `verify: N problems`면 종료 코드가 0이어도 실패로 다룬다. 마지막 줄 끝에 `rust (contiribution-xmas-tree-gpu): unformatted`가 붙으면 `cargo fmt --manifest-path .exact/gpu/Cargo.toml -p contiribution-xmas-tree-gpu`로 `gpu/`를 포맷하고 다시 돌린다. 보고서 전체를 읽는다.

이 한 명령이 하는 일은 다음과 같다. `app.contract`와 `app.ts`를 컴파일하고, `app.test.contract`의 테스트를 모두 돌리고, 첫 화면과 각 테스트가 끝난 화면을 390x844와 1280x900, 라이트와 다크로 검사하고, 접근성 트리와 최대 글자 크기에서의 넘침을 확인한다.

사람이 직접 보려면 `bun exact.mjs web`으로 dev 서버(`http://127.0.0.1:8765/`)를 띄운다. 이 서버는 포그라운드에 머무르므로 검증 실행에서는 쓰지 않는다.

## Doctor

```sh
.claude/skills/verify-xmas-tree/scripts/doctor.sh
```

읽기 전용이고 몇 초 안에 끝난다. 뭔가 이상하면 이것부터 돌린다. 검사 항목은 다음과 같다.

- Bun이 1.4.2 이상이고 rustup이 있는지.
- `.exact/checkout`이 Exact 체크아웃을 가리키는지. 가리키는 경로와 커밋을 출력한다.
- Exact 웹 툴체인(고정 Rust, wasm-bindgen, Binaryen, Chromium)이 그 체크아웃과 맞는지. 다르면 그대로 실행할 `setup` 명령을 출력한다. Exact는 매일 바뀌므로 체크아웃을 올린 뒤에는 이 줄이 자주 `FAIL`이 된다.
- `GITHUB_TOKEN`을 GitHub가 받아주는지. 이 줄만 `FAIL`이면 테스트와 `verify`는 그대로 통과한다(GitHub 응답을 가짜로 넣기 때문이다). 실제 GitHub를 부르는 live 구동만 못 한다.

## Drive

테스트 밖에서 화면을 직접 구동할 때는 agent를 쓴다. 한 명령에 여러 동작을 순서대로 넣는다.

```sh
bun exact.mjs agent web "type username torvalds" "tap submit" "clock data" "clock +40000" tree "state tree.total" "state drawn" "screenshot .exact/evidence/live-tree.png"
bun exact.mjs agent web --url "/tree?userName=torvalds" "clock data" "state drawn.stage" "clock +40000" "screenshot .exact/evidence/live-deeplink.png"
```

포그라운드로 실행하고 타임아웃은 120초로 둔다(실측 6초 안팎). agent 구동에서는 시간이 `clock` 동작으로만 흐른다. `clock data`는 응답을 도착시키고, 그 직후의 장면은 잔디 표(`drawn.stage`가 `calendar`)다. `clock +40000`은 40초를 진행시켜 등장 연출(약 7초), 눈(1년치 눈은 트리가 선 뒤 실측 18~24초), 통계의 페이드인을 끝낸다. 빈 날이 많은 해는 더 걸릴 수 있으니 `state drawn.snow`가 `settled`인지 보고, 아니면 `clock`을 더 진행한다. `sleep`으로 기다리지 않는다.

위 두 명령은 실제 GitHub를 부르므로 `doctor.sh`의 토큰 줄이 `ok`여야 한다. agent에는 응답을 가짜로 넣는 동작이 없다. 가짜 응답이 필요하면 `app.test.contract`에 테스트를 쓴다.

핸들은 `testId`다.

| 대상 | testId |
| --- | --- |
| 홈 화면 루트 | `home` |
| 사용자명 입력 | `username` |
| 제출 버튼 | `submit` |
| 트리 화면 루트 | `tree` |
| 트리 격자(캔버스와 상자 격자를 담는다) | `grid` |
| 상자 격자(WebGPU가 없을 때 보이는 2D 트리) | `boxes` |
| 3D 트리 캔버스(트리가 선 뒤 탭하면 그 자리에 눈이 내린다) | `scene` |
| 통계 | `total`, `green`, `snowy` |
| 공유 버튼과 그 문구 | `share`, `share-label` |
| 뒤로 | `back` |
| 로드 실패 문구 | `tree-error` |
| DOM 눈송이(홈, 그리고 WebGPU가 없을 때의 트리) | `home-flake-f<n>`, `tree-flake-f<n>` |

상태는 `state draft`, `state userName`, `state tree.green`, `state tree.flakes`처럼 읽는다. 장면이 알리는 값은 `state drawn`으로 읽는다. `presented`(캔버스가 첫 프레임을 화면에 냈다), `stage`(`calendar`, `highlight`, `gathering`, `tree`), `blocks`, `ornaments`, `days`(잔디 표의 칸 수), `flakes`(1년치 눈송이), `dropped`(탭으로 더한 눈송이), `grains`(쌓인 알갱이), `perched`(그중 트리 위), `snow`(`waiting`, `falling`, `settled`)다. 캔버스는 같은 내용을 `aria-description`으로, 연출 중임을 `aria-busy`로 드러낸다.

## Evidence

- `verify web --shots <dir>`가 `<dir>`에 첫 화면 4장(두 크기, 라이트와 다크)과 테스트마다 끝 화면 1장을 쓴다. 증거는 `.exact/evidence/<UTC 시각>/`에 둔다(`.exact/`는 gitignore돼 있다).
- `.exact/verify/web-findings.txt`와 `.exact/verify/properties.txt`는 마지막 `verify`의 finding과 영수증이다. 다음 실행이 덮어쓰므로 남길 것은 증거 디렉터리로 복사한다.
- 화면의 숫자는 테스트가 넣은 GitHub 응답으로 계산한 값과 비교한다. live 구동에서는 `state tree`의 값과 화면 문구를 함께 남긴다.
- `verify: clean`만 보고 끝내지 않는다. 트리가 그려진 스크린샷을 최소 한 장 직접 읽는다. 홈의 눈과 WebGPU가 없을 때의 눈은 CSS 애니메이션으로 움직이는 상자라서 스크린샷으로만 위치를 확인할 수 있다.
- 공유 버튼이 클립보드에 실제로 쓴 내용은 Exact의 테스트와 agent로 읽을 수 없다. 테스트는 `copyText`에 넘기는 값(`tree.origin`, `tree.path`)과 버튼 문구만 확인한다. 실제 클립보드는 `scripts/share-live.sh`로 증명한다.
- 트리 모양과 명암은 `tree.ts`가 정하고 `bun test`(`tree.test.ts`, 1초 안)가 성질을 단언한다. 잎 수가 green day 수와 같은지, 3단 이상이고 아래 단이 더 넓은지, 떠 있는 칸과 갇힌 빈칸이 없는지, 줄기와 별과 오너먼트의 자리, 진한 날이 그늘진 칸에 놓이는지, 같은 seed면 같은 그림인지 본다. 눈으로 볼 때는 먼저 `scripts/tree-preview.ts`로 가짜 1년치(green day 0, 8, 30, 120, 250, 365일, 옅은 잔디만, 진한 잔디 위주)를 PNG 한 장에 그려 읽고, 실제 사용자의 트리는 `scene-live.sh`의 `1-3d.png`를 읽는다.
- 3D 장면의 그림은 Contract 테스트가 단언하지 않는다. 테스트는 장면이 알리는 값(단계, 날 수, 눈송이 수, 알갱이 수, 눈 상태)과 탭이 눈을 더하는지만 본다. 캔버스 픽셀(잔디 표가 GitHub 응답과 칸마다 맞는지, 하늘로 올라가는지, 연출이 여러 프레임에 걸쳐 3D로 끝나는지, 눈이 하늘에서 내려 쌓이는지, 탭한 자리에 눈이 나타나는지, WebGPU가 없을 때 상자 격자가 보이는지)은 `scripts/scene-live.sh`로 증명한다.
- 눈이 닿고 쌓이는 움직임(조각마다 프레임당 이동, 트리 블록 침범, 허공에서 멈춤, 결정이 알갱이가 될 때의 끊김)은 `cargo test --manifest-path .exact/gpu/Cargo.toml -p contiribution-xmas-tree-gpu --release snow_on_the_tree -- --nocapture`가 순수 시뮬레이션에서 잰다(약 30초). 실제 트리 모양(`gpu/fixtures/`의 세 해)과 seed 세 개, 쌓인 뒤의 탭 세 번에서 60fps 프레임마다 모든 조각을 따라가고, 해마다 측정값 한 줄을 출력한다. `--release`를 빼면(debug 빌드, `verify`가 이렇게 돌린다) 거의 다 초록인 해 하나를 seed 하나로만 따라간다. 화면에서는 `scene-live.sh`의 22번이 트리를 탭한 뒤 쉴 때까지의 연속 프레임을 `22-at-1x-contact/`, `22-at-2x-contact/`에 남기고 앞 프레임의 눈에서 갈 수 없는 거리에 나타난 눈이 없는지 본다.

## Fixtures

만들거나 지우는 데이터는 없다. fixture는 `features/fixtures/README.md`에 적힌 GitHub 사용자명과, `app.test.contract` 안의 가짜 GitHub 응답 두 개다. 되돌릴 것이 없다.

## Cleanup

`verify`, `test`, `agent`, `share-live.sh`, `scene-live.sh`는 끝나면 자기 서버와 브라우저를 스스로 정리한다. 중단된 실행이 남긴 빌드 산출물은 `target/web-runs/` 아래에 있고 지워도 된다. `.exact/evidence/`는 지우지 않는다. 프로세스를 이름으로 죽이지 않는다.

## Helpers

| 스크립트 | 호출 | 역할 |
| --- | --- | --- |
| `scripts/doctor.sh` | `.claude/skills/verify-xmas-tree/scripts/doctor.sh` | 툴체인, Exact 체크아웃, GitHub 토큰을 읽기 전용으로 검사한다 |
| `scripts/share-live.sh` | `.claude/skills/verify-xmas-tree/scripts/share-live.sh [githubUser]` | 사이트를 빌드해 포트 8799(`VERIFY_PORT`)로 서빙하고, 진짜 헤드리스 Chrome에서 Share Link를 눌러 클립보드 내용을 읽는다. 실제 GitHub를 부른다. 포그라운드, 타임아웃 120초(실측 15초). 자기가 띄운 서버만 종료하고 증거를 `.exact/evidence/<UTC 시각>-share-live/`에 남긴다 |
| `scripts/share-live.mjs` | `share-live.sh`가 호출한다 | Chrome을 CDP로 구동하는 본체 |
| `scripts/scene-live.sh` | `.claude/skills/verify-xmas-tree/scripts/scene-live.sh [githubUser]` | 사이트를 빌드해 포트 8798(`VERIFY_PORT`)로 서빙하고, 진짜 헤드리스 Chrome에서 장면을 판정한다. 기다림은 고정 sleep이 아니라 캔버스의 `aria-description`과 `aria-busy`가 알리는 단계를 따른다. 줄 앞의 번호는 수용 기준 번호다. 9) 상자 격자보다 잔디 표가 먼저 보이고, CDP로 가로챈 GitHub 응답의 날마다 잔디 표 스크린샷의 그 주와 요일 자리에 칸이 있으며 색이 단계마다 하나다 16) 가장 바쁜 날들이 스프링으로 튀어 오르는 공이 된다 21) 잔디 표가 통째로 화면 위로 올라가 하늘로 눕고, 눈이 다 내린 뒤에는 하늘이 남지 않는다 6) 눈송이 수가 `365 - green days`이고 내리는 동안 프레임이 바뀐다 18) 홀로 내리는 결정의 화면 폭 중앙값이 1.1~1.45칸이다. 결정 하나는 3칸 안이고 픽셀 수가 큐브 13개의 앞면(한 변 0.16칸)을 넘지 않는 덩어리로 고르므로, 붙어 내리는 두 결정은 하나로 세지 않는다 20) 첫 눈이 하늘 띠에서 나오고, 허공에서 갑자기 생기는 눈이 없으며, 결정이 위로 오르지 않는다(가장 크게 오른 두 프레임은 `20-rise-before.png`, `20-rise-after.png`) 15) 오너먼트 수가 상위 5 %다 7) 눈이 다 쌓이면 화면이 멈춘다 17) 알갱이 수가 눈송이 수 x 13이고 눈이 트리에도 얹힌다 1) 3D로 그려졌다 10) 모으기가 여러 프레임에 걸치고 3D 트리로 끝난다 3) 연출 중의 탭은 무시되고, 1x와 2x에서 트리 위와 빈 하늘을 탭하면 새 눈이 포인터 자리(가운데 1칸, 전부 2칸 안)에 나타나며, 탭과 Enter가 눈을 더하고 통계는 그대로이고, 알갱이 9750개에서 멈춘다 22) 트리를 탭한 뒤 쉴 때까지 연속 프레임에서 앞 프레임의 눈에서 갈 수 없는 거리에 나타난 눈이 없다 11) Reduce Motion으로 열면 잔디 표 없이 눈까지 쌓인 트리로 시작한다 5) WebGPU를 끈 Chrome에서 상자 격자, 통계 세 줄, DOM 눈이 보이고 캔버스는 누를 수 없다. 빈 날이 100개 이상인 해는 결정끼리 붙어 하나씩 따라갈 수 없으면 18과 20의 오름 측정을 `SKIP`으로 알린다(PASS로 세지 않는다). 그런 판정은 빈 날이 적은 해(torvalds)로 한다. 실제 GitHub를 부른다. 포그라운드, 타임아웃 600초(실측 torvalds 4분 30초, gvanrossum 5분). 줄마다 `PASS`, `FAIL`, `SKIP`을 내고 하나라도 실패하면 종료 코드 1이다. 증거는 `.exact/evidence/<UTC 시각>-scene-live/`(연출 프레임 전부는 `10-frames/`, 눈이 내리는 동안 한 장 걸러 `6-frames/`, 탭 뒤 연속 프레임은 `22-at-1x-contact/`, `22-at-2x-contact/`) |
| `scripts/scene-live.mjs` | `scene-live.sh`가 호출한다 | Chrome을 CDP로 구동하고 스크린샷 PNG를 직접 디코딩해 비교하는 본체 |
| `scripts/tree-preview.ts` | `bun .claude/skills/verify-xmas-tree/scripts/tree-preview.ts [--seed N] [--only <이름 일부,...>] [--panel px] [--out file.png] [--reply github.json]` | 앱을 빌드하지 않고 `tree.ts`로 가짜 1년치 트리를 지어 평면 그림과 블록의 대략적인 3D 그림을 나란히 PNG 한 장에 그린다(기본 `.exact/evidence/tree-preview.png`). 케이스마다 격자 크기, 칸 종류별 수, 크라운 행 너비를 출력한다. `--reply`는 저장해 둔 GitHub GraphQL 응답을 그린다. 실측 0.4초 |
