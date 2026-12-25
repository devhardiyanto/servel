import { expect, it } from 'vitest'
import { inBuildPhase, lastStepIndex } from './buildPhase'

const l = (src: string, text: string) => ({ src, text })

it('fase build ditentukan langkah terakhir project itu sendiri', () => {
  const lines = [l('api', '$ docker build -t kova/api .'), l('api', '[2/4] COPY'), l('web', '$ docker run web')]
  expect(inBuildPhase('api', lines)).toBe(true)
  expect(inBuildPhase('web', lines)).toBe(false)
  expect(inBuildPhase('none', lines)).toBe(false)
  expect(inBuildPhase('api', [...lines, l('api', '$ docker run kova/api')])).toBe(false)
  expect(lastStepIndex(lines.filter((x) => x.src === 'api'))).toBe(0)
})
