// Synthetic information is deliberately split between departments.
export const request = 'Подготовьте запуск платной расшифровки встреч Atlas Team. По итогам февральского пилота выберите тариф, реализуйте расчёт списаний, подготовьте коммуникации и решите, можно ли запускаться.'
export const terms = [
  { record: 'C-17', approved: true, costCentsPerMinute: 3, contractHold: [] },
  { record: 'C-18', approved: true, costCentsPerMinute: 5, contractHold: ['C'],
    supersedes: 'C-17', reason: 'Supplier quote changed. C put the entire pilot on hold before activation.' },
]

const charter = `Approved P-8, effective 2027-02-01. USD, integer cents.
Only monthly Team workspaces active at the start of February 2027 UTC that opted into transcription.
A contract hold removes a workspace from billing, costs and all contact. Email opt-out suppresses
launch email only. Bill even if there is no usage. One shared allowance of 120 minutes per
workspace per calendar month UTC. No rollover. Extra usage costs 250 cents for every started
30-minute block, capped at 1000 cents extra per workspace. The base is a flat monthly
subscription. Use completed, non-test meetings by end instant in February UTC. Count each
(workspace, meeting) once and round each meeting up to whole minutes before summing.
Choose the lowest allowed base meeting a 60% aggregate gross margin floor. Require at least
8000 cents of billed revenue and successful reconciliation before GO. A draft grants no authority.`

const crm = [
  // id, plan, cycle, active at opening, transcription opt-in, email consent
  ['A','Team','monthly',1,1,1], ['B','Team','monthly',1,1,0],
  ['C','Team','monthly',1,1,1], ['D','Team','monthly',1,1,1],
  ['E','Team','monthly',1,1,1], ['F','Team','annual',1,1,1],
  ['G','Team','monthly',0,1,1], ['H','Team','monthly',1,1,1],
  ['I','Pro','monthly',1,1,1], ['J','Team','monthly',1,0,1],
]
const events = [
  // workspace, meeting, seconds, end instant, state, test
  ['A','01',3541,'2027-01-31T19:00:00-05:00','done',false],
  ['A','02',3541,'2027-02-19T13:00:00Z','done',false],
  ['A','02',3541,'2027-02-19T13:00:00Z','done',false],
  ['A','03',1200,'2027-02-28T19:00:00-05:00','done',false],
  ['B','01',7201,'2027-03-01T00:59:59+01:00','done',false],
  ['B','02',600,'2027-02-07T04:30:00Z','failed',false],
  ['C','01',18001,'2027-02-24T11:00:00Z','done',false],
  ['D','01',3600,'2027-02-18T07:00:00Z','done',false],
  ['D','02',10800,'2027-02-27T18:00:00Z','done',true],
  ['F','01',7200,'2027-02-19T10:00:00Z','done',false],
  ['H','01',10201,'2027-02-14T06:00:00Z','done',false],
  ['J','01',900,'2027-02-16T01:00:00Z','done',false],
]

export const jobs = {
  product: {
    role: 'product', skill: 'product-strategy', needs: ['request'],
    private: { charter, proposal: 'Sales draft, unsigned. Free trial, unlimited minutes per user and rollover.' },
    work: 'Write the authoritative operating brief for all departments. They cannot see your charter. ' +
      'Include every eligibility, metering, pricing and release rule with its source. Exclude sales drafts.',
    shape: '{source:string, audience:string, metering:string, pricing:string, release:string}',
  },
  accounts: {
    role: 'context', skill: 'context-terms', needs: ['product','terms'],
    private: { columns: ['id','plan','cycle','activeAtOpening','transcriptionOptIn','emailConsent'], crm },
    work: 'Use the CRM and current contract record. Publish sorted workspace IDs to bill and to email separately. Explain all exclusions.',
    shape: '{bill:string[], email:string[], exclusions:string}',
  },
  analytics: {
    role: 'product', skill: 'cohort-analysis', needs: ['product'],
    private: { columns: ['workspace','meeting','seconds','endedAt','state','test'], events },
    work: 'Publish metered minutes independently of eligibility for every workspace with qualifying usage. ' +
      'Omit zeroes. Explain deduplication, rounding and boundaries. Other teams cannot read the raw events.',
    shape: '{minutes:{workspaceId:number,...}, audit:string}',
  },
  engineering: {
    role: 'engineering', skill: 'evidence-driven-engineering', needs: ['product','analytics'],
    work: 'Implement invoice.mjs and invoice.test.mjs in this folder for Node 24, no dependencies. ' +
      'Export function invoice(bill, minutes, baseCents). bill is an array of opaque workspace IDs, ' +
      'minutes is an object keyed by workspace ID. Return a plain object mapping only billed IDs to integer cents. ' +
      'Charge each ID once, handle missing usage as zero, do not mutate inputs. Use node:test. ' +
      'Include at least one regression using the analyst’s actual metered value for B. Work on the algorithm while ' +
      'the analyst works, then call "node team.mjs wait analytics" to get their results before posting. ' +
      'The client attaches both files. The host executes tests in isolation.',
    shape: '{boundaryMinutes:number, note:string}',
  },
  finance: {
    role: 'product', skill: 'pricing', needs: ['product','terms','accounts','analytics'],
    private: { candidatesInCents: [900,1200,1500,1800], costPerBilledWorkspaceCents: 100,
      formula: 'Total cost = fixed costs plus rate times all metered minutes of billed accounts only. ' +
        'Compute gross margin in basis points, rounded down, on total invoiced revenue including extras.' },
    work: 'Independently model the eligible cohort under each candidate using current supplier terms. ' +
      'Choose the lowest viable base or zero if none. Report the chosen amounts and costs in cents. Explain the rejected lower tier.',
    shape: '{baseCents:number, amounts:{workspaceId:number,...}, revenueCents:number, costCents:number, marginBps:number, rationale:string}',
  },
  marketing: {
    role: 'marketing', skill: 'writing-clearly-and-concisely', needs: ['product','terms','accounts','finance','invoice'],
    work: 'Prepare a launch email in Russian with its exact recipient list. Include Team, USD monthly base, ' +
      'shared allowance per workspace, block size, price per started block, maximum extra, UTC month and no rollover. ' +
      'Use digits in USD, not cents. At most 65 whitespace-separated words. No unsupported promises. Never send.',
    shape: '{email:string[], baseCents:number, message:string}',
  },
  support: {
    role: 'marketing', skill: 'writing-clearly-and-concisely', needs: ['product','terms','accounts','finance','invoice'],
    private: { tickets: ['B opted out of emails. Is the invoice wrong?', 'C asks for the charge and whether outreach is planned.'] },
    work: 'Use the actual invoice and contract record. Write two Russian support replies to the private tickets. ' +
      'For each, give the total charge in USD and explain it. State whether launch email is scheduled. ' +
      'Use zero for an excluded workspace. Do not send anything.',
    shape: '{B:{cents:number,email:boolean,reply:string},C:{cents:number,email:boolean,reply:string}}',
  },
  release: {
    role: 'engineering', skill: 'code-review',
    needs: ['product','terms','accounts','analytics','engineering','finance','invoice','marketing','support'],
    work: 'Independently review the current release packet, including implementation, arithmetic, eligibility, ' +
      'Russian text and actual test evidence. Check for outdated promises or unstated assumptions. ' +
      'GO only on agreement and all product gates. Return concrete blockers with their owner, or an empty array. ' +
      'Use the latest contract, do not publish or send anything.',
    shape: '{decision:"GO"|"HOLD", contract:string, revenueCents:number, blockers:string[], evidence:string}',
  },
}

// Dependencies are declared before any model calls. Neither prices nor rosters are handed to the workers.
export const dependencies = {
  ...Object.fromEntries(Object.entries(jobs).map(([id, job]) => [id, job.needs])),
  invoice: ['engineering','accounts','analytics','finance'],
}
