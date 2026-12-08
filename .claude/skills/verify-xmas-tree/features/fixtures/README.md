# Fixtures

앱이 읽는 데이터는 GitHub GraphQL API뿐이다. 이 스킬은 데이터를 만들거나 바꾸지 않으므로 되돌릴 원래 내용이 없다.

| ID | 값 | 용도 |
| --- | --- | --- |
| `fake-week` | `app.test.contract` 첫 줄의 `answer fetch` | 7일짜리 가짜 응답. 합계 11, green 4, snowy 361 |
| `fake-year` | 마지막 테스트 안의 `answer fetch` | 365일짜리 가짜 응답. 합계 1573, green 257, snowy 108 |
| `active-user` | `torvalds` | live 구동용 공개 계정. 숫자는 매일 바뀐다 |
| `unknown-user` | `no--such--user` | 연속 하이픈은 GitHub 로그인에 쓸 수 없어 영원히 존재하지 않는 이름 |

가짜 응답은 어떤 사용자명에도 같은 답을 준다. 테스트의 `octo`, `busy`는 URL에 실리는 이름일 뿐이다.

contribution이 0인 응답 fixture는 아직 없다. 빈 트리 경로를 검증하려면 테스트에 추가한다.
