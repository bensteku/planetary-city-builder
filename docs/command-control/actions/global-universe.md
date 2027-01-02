# Global universe reconstruction action

`rebuild_global_universe` reconstructs the authoritative global catalog, starfield and active system from a caller-supplied `world_seed` and a complete normalized `settings` object. Copy `settings` from `game.universe`; edit `system_count` and `maximum_system_count` as needed, keeping `system_count <= maximum_system_count <= 1,024` and both values within the reported retained-record and deterministic work budgets. `game.universe.resource_estimate` reports the two preflight estimates for the installed settings. The development startup setting is 32 systems; change `DEFAULT_GLOBAL_SYSTEM_COUNT` to retune it quickly. The same `system_count` action field can later support a user-selected population.

```json
{
  "schema_version": 1,
  "request_id": "world-rebuild-01",
  "action": {
    "type": "rebuild_global_universe",
    "world_seed": 731,
    "settings": "<complete settings object returned by game.universe>"
  }
}
```

Replace the placeholder with the complete JSON object returned in `game.universe.settings`. The action uses the same typed validation, queue and scene-replacement path for the `G` keyboard shortcut, `game.action` and `game.run_scenario`. The `G` shortcut passes the currently installed settings; API and scenario requests may supply different validated settings. A successful HTTP submission is queued; poll `game.command_status` to learn when scene replacement completes.

The active stable `SystemId` is retained when it exists in the rebuilt catalog. Otherwise the first catalog record in stable ID order becomes active. Its system scene and starfield view are rebuilt together. The sandbox clock, display scale and starfield presentation settings remain in their current resources.

Global population settings use the ordinary default system-generation config. The manually generated startup system keeps its separate M1 showcase config and is replaced on the first successful global rebuild. If caller-supplied settings include a constraint that one generated system cannot satisfy, the command is rejected with a generation error containing the zero-based catalog slot and stable `SystemId`. The existing universe and scene remain installed; generation never retries with a different seed or silently changes settings.

The current path is synchronous. Generation pauses window updates until the catalog and starfield finish rebuilding. On the recorded AMD Ryzen 7 9800X3D release profile, the latest direct rebuild from the startup showcase to 1,024 default systems took 15.89 seconds for generation plus 0.57 seconds for scene replacement, with a 16.55-second maximum frame. Afterward the 120-frame p95 returned to 14.4 ms. The [M2 final brief](../../milestones/M2-final.md#bounds-performance-evidence-and-limits) records the current population bounds and performance caveat.
