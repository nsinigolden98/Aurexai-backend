import {apiRequest,adminPath} from '../api/client';export const reportsService={get:(report:string)=>apiRequest<unknown>(adminPath(`reports/${encodeURIComponent(report)}/`))};
