/** The `ProjectService` answers the workspace specs' in-memory backends repeat. */
import { create } from "@bufbuild/protobuf";
import {
  ListProjectBranchesResponseSchema,
  ListProjectsResponseSchema,
  type ProjectEntry,
} from "tddy-client-web/gen/project_pb";

/** What a daemon answers `ProjectService.ListProjects` with. */
export function listedProjects(projects: ProjectEntry[]) {
  return create(ListProjectsResponseSchema, { projects });
}

/** What a daemon answers `ProjectService.ListProjectBranches` with. */
export function listedBranches(branches: string[], defaultRemote: string) {
  return create(ListProjectBranchesResponseSchema, { branches, defaultRemote });
}
