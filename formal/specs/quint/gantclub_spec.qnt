// Formal specification of core GANT Club concurrency, OAuth, and RBAC requirements.
//
// Run random simulation:
//   quint run formal/specs/quint/gantclub_spec.qnt --invariant=allInvariants --max-samples=10000
// Verify via Apalache / Z3:
//   quint verify formal/specs/quint/gantclub_spec.qnt --invariant=allInvariants --max-steps=6

module gantclub_spec {
  type Role = str // "member" | "admin"

  // 1. Optimistic concurrency (If-Match) between Admin UI and MCP writes.
  var catalogVersion: int
  var adminWriteOk: bool
  var mcpWriteOk: bool

  // 2. Single-use OAuth state tokens.
  var issuedTokens: Set[str]
  var consumedTokens: Set[str]
  var replayDetected: bool

  // 3. RBAC roles and env-pinned administrators.
  var roles: str -> Role
  val envAdmins: Set[str] = Set("admin@example.org")
  val users: Set[str] = Set("admin@example.org", "member@example.org", "editor@example.org")

  action init = all {
    catalogVersion' = 1,
    adminWriteOk' = false,
    mcpWriteOk' = false,
    issuedTokens' = Set("tok-1", "tok-2"),
    consumedTokens' = Set(),
    replayDetected' = false,
    roles' = Map(
      "admin@example.org" -> "admin",
      "member@example.org" -> "member",
      "editor@example.org" -> "member",
    ),
  }

  // Two writers both read version 1 and try to commit with If-Match: 1.
  action writeAdmin(expected: int) = all {
    expected == catalogVersion,
    catalogVersion' = catalogVersion + 1,
    adminWriteOk' = true,
    mcpWriteOk' = mcpWriteOk,
    issuedTokens' = issuedTokens,
    consumedTokens' = consumedTokens,
    replayDetected' = replayDetected,
    roles' = roles,
  }

  action writeMcp(expected: int) = all {
    expected == catalogVersion,
    catalogVersion' = catalogVersion + 1,
    adminWriteOk' = adminWriteOk,
    mcpWriteOk' = true,
    issuedTokens' = issuedTokens,
    consumedTokens' = consumedTokens,
    replayDetected' = replayDetected,
    roles' = roles,
  }

  // Consume an OAuth flow state token atomically (mirrors take_oauth_flow).
  action consumeOAuthToken(tok: str) = all {
    issuedTokens.contains(tok),
    not(consumedTokens.contains(tok)),
    consumedTokens' = consumedTokens.union(Set(tok)),
    issuedTokens' = issuedTokens,
    replayDetected' = replayDetected,
    catalogVersion' = catalogVersion,
    adminWriteOk' = adminWriteOk,
    mcpWriteOk' = mcpWriteOk,
    roles' = roles,
  }

  // Change member role (mirrors POST /api/member/role guards).
  action changeRole(actor: str, target: str, nextRole: Role) = all {
    users.contains(actor),
    users.contains(target),
    roles.get(actor) == "admin",
    not(actor == target and nextRole == "member"),
    not(envAdmins.contains(target) and nextRole == "member"),
    roles' = roles.set(target, nextRole),
    catalogVersion' = catalogVersion,
    adminWriteOk' = adminWriteOk,
    mcpWriteOk' = mcpWriteOk,
    issuedTokens' = issuedTokens,
    consumedTokens' = consumedTokens,
    replayDetected' = replayDetected,
  }

  action step = any {
    writeAdmin(1),
    writeMcp(1),
    nondet tok = oneOf(issuedTokens)
    consumeOAuthToken(tok),
    nondet actor = oneOf(users)
    nondet target = oneOf(users)
    nondet nextRole = oneOf(Set("member", "admin"))
    changeRole(actor, target, nextRole),
  }

  // Safety 1: Both concurrent writers using If-Match: 1 can NEVER succeed.
  val noLostUpdate: bool = not(adminWriteOk and mcpWriteOk)

  // Safety 2: Every consumed OAuth token must have been issued, and no replay occurred.
  val oauthSingleUse: bool = consumedTokens.subseteq(issuedTokens) and not(replayDetected)

  // Safety 3: Env-pinned admins remain admin and at least one admin always exists.
  val alwaysHasAdmin: bool =
    envAdmins.forall(a => roles.get(a) == "admin") and
    users.exists(u => roles.get(u) == "admin")

  val allInvariants: bool = noLostUpdate and oauthSingleUse and alwaysHasAdmin
}
